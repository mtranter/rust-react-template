use super::*;

impl Worker {
    /// Copies the next chunk (1000 events unless
    /// [`backfilling_in_chunks_of`](Self::backfilling_in_chunks_of) says
    /// otherwise) of one unfinished backfill into its queue, as jobs
    /// due now, and moves its cursor past them in the same transaction, so a
    /// worker that dies loses nothing and the next one carries on. Returns how
    /// many events it copied; 0 once no backfill has any left to copy. Any
    /// worker copies any backfill, as any relays any event; two never copy
    /// the same one at once, and neither waits for the other.
    ///
    /// The events are fixed when `migrate` registers the backfill, so the
    /// relay never races it, and compaction leaves them until they are
    /// copied. Copying in `seq` order copies each key's versions in order,
    /// and [`run_next`](Self::run_next) holds a key's live events back until
    /// its earlier ones are copied.
    pub async fn backfill(&self) -> AppResult<u64> {
        loop {
            match self.copy_chunk().await? {
                Some(0) => continue,
                Some(copied) => return Ok(copied),
                None => return Ok(0),
            }
        }
    }

    /// `None` when no backfill is left unfinished; `Some(0)` when one finished.
    async fn copy_chunk(&self) -> AppResult<Option<u64>> {
        let mut tx = self.pool.begin().await.map_err(AppError::internal)?;
        let Some(backfill) = sqlx::query!(
            r#"
            SELECT b.queue, b.event_type, b.topic, b.through_batch, b.after_seq,
                   s.retired_at IS NOT NULL AS "retired!"
            FROM messaging.backfill b
            JOIN messaging.subscription s USING (queue, event_type)
            WHERE b.completed_at IS NULL
            ORDER BY b.registered_at, b.queue, b.event_type
            LIMIT 1
            FOR UPDATE OF b SKIP LOCKED
            "#,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(AppError::internal)?
        else {
            return Ok(None);
        };
        let span = tracing::info_span!(
            "backfill_chunk",
            queue = backfill.queue,
            event_type = backfill.event_type,
            events = Empty,
        );
        async move {
            let now = self.clock.now();
            let chunk = if backfill.retired {
                None
            } else {
                let chunk = sqlx::query!(
                    r#"
                WITH chunk AS (
                    SELECT seq, key, version, payload FROM messaging.outbox
                    WHERE topic = $1 AND event_type = $2
                      AND seq > $3 AND relay_batch <= $4
                    ORDER BY seq
                    LIMIT $5
                ), copied AS (
                    INSERT INTO messaging.job
                        (queue, event_type, key, version, payload, outbox_seq, run_at,
                         max_attempts, created_at)
                    SELECT $6, $2, key, version, payload, seq, $7, $8, $7
                    FROM chunk ORDER BY seq
                )
                SELECT max(seq) AS last_seq, count(*) AS "copied!" FROM chunk
                "#,
                    backfill.topic,
                    backfill.event_type,
                    backfill.after_seq,
                    backfill.through_batch,
                    self.backfill_chunk,
                    backfill.queue,
                    now,
                    MAX_ATTEMPTS,
                )
                .fetch_one(&mut *tx)
                .await
                .map_err(AppError::internal)?;
                chunk.last_seq.map(|last_seq| (last_seq, chunk.copied))
            };
            // A retired subscription's backfill completes with nothing copied: its
            // queue's jobs are dead letters.
            let (after_seq, completed_at, copied) = match chunk {
                Some((last_seq, copied)) => (last_seq, None, copied),
                None => (backfill.after_seq, Some(now), 0),
            };
            sqlx::query!(
                r#"
            UPDATE messaging.backfill SET after_seq = $3, completed_at = $4
            WHERE queue = $1 AND event_type = $2
            "#,
                backfill.queue,
                backfill.event_type,
                after_seq,
                completed_at,
            )
            .execute(&mut *tx)
            .await
            .map_err(AppError::internal)?;
            if completed_at.is_some() {
                tracing::info!(
                    queue = backfill.queue,
                    event_type = backfill.event_type,
                    "backfill complete"
                );
            }
            tx.commit().await.map_err(AppError::internal)?;
            Span::current().record("events", copied);
            Ok(Some(copied as u64))
        }
        .instrument(span)
        .await
    }
}
