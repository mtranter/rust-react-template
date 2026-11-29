use super::*;

impl Worker {
    /// Every `E` published so far, oldest first: for tests and diagnostics.
    pub async fn published<E: Event>(&self) -> AppResult<Vec<EnvelopeOf<E>>> {
        self.published_after::<E>(0).await
    }

    /// Where the outbox ends now: pass it to
    /// [`published_after`](Self::published_after) to leave out what was
    /// published before, such as a test's seeds.
    pub async fn outbox_end(&self) -> AppResult<i64> {
        sqlx::query_scalar!(r#"SELECT coalesce(max(seq), 0) AS "end!" FROM messaging.outbox"#)
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::internal)
    }

    /// Every `E` published since the outbox ended at `end`, oldest first.
    pub async fn published_after<E: Event>(&self, end: i64) -> AppResult<Vec<EnvelopeOf<E>>> {
        let payloads = sqlx::query_scalar!(
            r#"
            SELECT payload FROM messaging.outbox
            WHERE topic = $1 AND event_type = $2 AND seq > $3
            ORDER BY seq
            "#,
            <E::Topic as Topic>::NAME,
            E::TYPE,
            end,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::internal)?;
        payloads
            .into_iter()
            .map(|payload| serde_json::from_value(payload).map_err(AppError::internal))
            .collect()
    }

    pub async fn dead_letters(&self) -> AppResult<Vec<DeadLetter>> {
        sqlx::query_as!(
            DeadLetter,
            r#"
            SELECT queue, payload, attempts, last_error FROM messaging.job
            WHERE dead_at IS NOT NULL
            ORDER BY dead_at, id
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::internal)
    }
}
