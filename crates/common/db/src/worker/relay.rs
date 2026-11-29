use super::*;

impl Worker {
    /// Copies a batch of undispatched events into the queues registered for
    /// them in `messaging.subscription`, whatever this worker's own handlers.
    /// Returns how many events it dispatched; one nobody subscribes to is just
    /// marked dispatched. Only one relay runs at a time; another returns 0.
    ///
    /// A key's versions commit in order (each save waits on the row lock of the
    /// one before), so a statement that sees one sees every earlier one: with one
    /// relay at a time, reading in `seq` order, a key's earlier job always exists,
    /// ran, or was filtered out before its later one does.
    pub async fn relay(&self) -> AppResult<usize> {
        let mut tx = self.pool.begin().await.map_err(AppError::internal)?;
        // Its own statement, so the batch's snapshot is taken once the lock is held.
        let relaying = sqlx::query_scalar!(
            r#"SELECT pg_try_advisory_xact_lock($1) AS "locked!""#,
            RELAY_LOCK,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::internal)?;
        if !relaying {
            return Ok(0);
        }
        let seqs = sqlx::query_scalar!(
            r#"
            SELECT seq FROM messaging.outbox
            WHERE dispatched_at IS NULL
            ORDER BY seq
            LIMIT $1
            "#,
            RELAY_BATCH,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(AppError::internal)?;
        if seqs.is_empty() {
            return Ok(0);
        }
        // Begun only once there is a batch, so an idle worker's polls export nothing.
        let span = tracing::info_span!("relay_batch", events = seqs.len());
        self.dispatch(tx, &seqs).instrument(span).await?;
        Ok(seqs.len())
    }

    async fn dispatch(
        &self,
        mut tx: sqlx::Transaction<'static, sqlx::Postgres>,
        seqs: &[i64],
    ) -> AppResult<()> {
        let now = self.clock.now();
        sqlx::query!(
            r#"
            UPDATE messaging.outbox
            SET dispatched_at = $1, relay_batch = (SELECT nextval('messaging.relay_batch'))
            WHERE seq = ANY($2)
            "#,
            now,
            seqs,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal)?;
        sqlx::query!(
            r#"
            INSERT INTO messaging.job
                (queue, event_type, key, version, payload, outbox_seq, run_at, max_attempts,
                 created_at)
            SELECT queue, event_type, key, version, payload, seq, $2, $3, $2
            FROM messaging.delivery
            WHERE seq = ANY($1)
            ORDER BY seq, queue
            "#,
            seqs,
            now,
            MAX_ATTEMPTS,
        )
        .execute(&mut *tx)
        .await
        .map_err(AppError::internal)?;
        tx.commit().await.map_err(AppError::internal)
    }
}
