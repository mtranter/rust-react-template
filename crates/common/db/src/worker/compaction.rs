use super::*;

impl Worker {
    /// Deletes every relayed event older than its registered topic's
    /// retention by the worker's clock, but never its key's latest version,
    /// a deletion's included: the outbox keeps the latest state of every key.
    /// Nor one an unfinished backfill has yet to copy: its replacement may be
    /// later than the events [`caught_up`](crate::caught_up) waits for, so a
    /// copy would be served without its key until that one is handled.
    /// Returns how many it deleted. Runs alongside the relay, publishers and
    /// other compactions: a row is deleted only while a later version of its
    /// key exists, which nothing deletes unless a still later one does.
    /// Deliveries are copies, so `messaging.job` is untouched.
    #[tracing::instrument(name = "compaction", skip_all, fields(deleted = Empty))]
    pub async fn compact(&self) -> AppResult<u64> {
        let now = self.clock.now();
        let mut deleted = 0;
        loop {
            let batch = sqlx::query!(
                r#"
                DELETE FROM messaging.outbox WHERE seq IN (
                    SELECT o.seq FROM messaging.outbox o
                    JOIN messaging.topic t ON t.name = o.topic
                    WHERE o.dispatched_at IS NOT NULL
                      AND o.occurred_at < $1::timestamptz - t.retention
                      AND EXISTS (
                          SELECT 1 FROM messaging.outbox later
                          WHERE later.topic = o.topic AND later.key = o.key
                            AND later.version > o.version
                      )
                      AND NOT EXISTS (
                          SELECT 1 FROM messaging.backfill b
                          WHERE b.completed_at IS NULL AND b.topic = o.topic
                            AND b.event_type = o.event_type
                            AND o.seq > b.after_seq AND o.relay_batch <= b.through_batch
                      )
                    LIMIT $2
                )
                "#,
                now,
                COMPACT_BATCH,
            )
            .execute(&self.pool)
            .await
            .map_err(AppError::internal)?
            .rows_affected();
            deleted += batch;
            // Not `< COMPACT_BATCH`: a batch comes up short when another
            // compaction took some of its rows, with more still to delete.
            if batch == 0 {
                break;
            }
        }
        Span::current().record("deleted", deleted);
        tracing::info!(deleted, "outbox compacted");
        Ok(deleted)
    }

    /// [`compact`](Self::compact)s at a worker's first call, then at its
    /// first call once `compact_every` has passed since the last, by its
    /// clock. Workers don't coordinate: each compacts on its own schedule,
    /// which `compact` makes safe. The time is taken before compacting, so a
    /// failed compaction waits for the next period rather than the next poll;
    /// so does one refused for this worker's clock, when
    /// [`checking_its_clock`](Self::checking_its_clock).
    pub async fn compact_if_due(&self) -> AppResult<()> {
        let now = self.clock.now();
        {
            let mut last = self.last_compacted.lock().expect("not poisoned");
            if last.is_some_and(|last| now < last + self.compact_every) {
                return Ok(());
            }
            *last = Some(now);
        }
        if self.checks_clock_before_compacting {
            self.check_clock().await?;
        }
        self.compact().await?;
        Ok(())
    }
}
