use super::*;

impl Worker {
    /// Claims and runs the job due first, if any, of the subscriptions this
    /// worker serves, and of those only one whose key has no earlier version
    /// still to run in its queue: running, backing off, waiting for a worker
    /// that can decode it, or not yet copied by its queue's backfill. A job's
    /// row lasts until the transaction handling it commits, so a key's next
    /// version waits for that. The claim counts as an attempt, so a job whose
    /// worker died (or whose handler outran the lease) on its last attempt is
    /// dead-lettered when next claimed, without running its handler again.
    /// It looks up each subscription's first due job by index, so jobs no
    /// running worker serves cost nothing; it briefly locks one per
    /// subscription, which other workers skip.
    pub async fn run_next(&self) -> AppResult<bool> {
        let now = self.clock.now();
        let (queues, event_types): (Vec<_>, Vec<_>) = self
            .handlers
            .claims()
            .map(|c| (c.queue, c.event_type))
            .unzip();
        let claimed = sqlx::query_as!(
            Claimed,
            r#"
            UPDATE messaging.job SET attempts = attempts + 1, run_at = $2
            WHERE id = (
                SELECT due.id
                FROM unnest($3::text[], $4::text[]) AS served (queue, event_type)
                CROSS JOIN LATERAL (
                    SELECT id, run_at FROM messaging.job j
                    WHERE queue = served.queue AND event_type = served.event_type
                      AND dead_at IS NULL AND run_at <= $1
                      AND NOT EXISTS (
                          SELECT 1 FROM messaging.job earlier
                          WHERE earlier.queue = j.queue AND earlier.key = j.key
                            AND earlier.version < j.version AND earlier.dead_at IS NULL
                      )
                      AND NOT EXISTS (
                          SELECT 1 FROM messaging.backfill b
                          JOIN messaging.outbox uncopied
                            ON uncopied.topic = b.topic AND uncopied.event_type = b.event_type
                          WHERE b.queue = j.queue AND b.completed_at IS NULL
                            AND uncopied.key = j.key AND uncopied.version < j.version
                            AND uncopied.seq > b.after_seq
                            AND uncopied.relay_batch <= b.through_batch
                      )
                    ORDER BY run_at, id
                    LIMIT 1
                    FOR UPDATE SKIP LOCKED
                ) AS due
                ORDER BY due.run_at, due.id
                LIMIT 1
            )
            RETURNING id, queue, event_type, key, version, payload, attempts, max_attempts
            "#,
            now,
            now + LEASE,
            &queues as &[&str],
            &event_types as &[&str],
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::internal)?;
        let Some(job) = claimed else {
            return Ok(false);
        };
        self.run_job(&job).instrument(job_span(&job)).await?;
        Ok(true)
    }

    async fn run_job(&self, job: &Claimed) -> AppResult<()> {
        if job.attempts > job.max_attempts {
            self.abandon(job).await?;
            Span::current().record("otel.status_code", "error");
            return Ok(());
        }
        self.attempts.record(&job.queue, job.attempts);
        if let Err(err) = self.complete(job).await {
            self.fail(job, &err).await?;
            Span::current().record("otel.status_code", "error");
        }
        Ok(())
    }

    /// The handler's writes and the job's removal commit together, and only
    /// if this run removes the job, so a handler that only writes to the
    /// database takes effect exactly once, even past its lease: a run another
    /// worker completed first rolls its writes back. The removal ignores
    /// `dead_at`, so a dead letter whose slow handler succeeds is removed. A
    /// deferred job rescheduled or cancelled while it ran (a new `version`, or
    /// no row) is not removed, so that run's writes roll back too.
    async fn complete(&self, job: &Claimed) -> AppResult<()> {
        let mut tx = begin(&self.pool).await?;
        self.handlers
            .handle(&job.queue, &mut tx, job.payload.clone())
            .await?;
        let removed = sqlx::query!(
            "DELETE FROM messaging.job WHERE id = $1 AND version = $2",
            job.id,
            job.version,
        )
        .execute(conn(&mut tx))
        .await
        .map_err(AppError::internal)?
        .rows_affected();
        if removed == 0 {
            tracing::warn!(
                queue = job.queue,
                "job already completed by another worker (its lease ran out), or \
                 rescheduled or cancelled while it ran, so this run's writes are rolled back"
            );
            return Ok(());
        }
        tx.commit().await
    }

    /// A job dead-lettered while its handler ran (retired, or abandoned as
    /// unfinished) stays dead with the reason it was given, rather than
    /// being revived to retry; a deferred job rescheduled while it ran keeps
    /// its new time and attempts.
    async fn fail(&self, job: &Claimed, err: &AppError) -> AppResult<()> {
        let now = self.clock.now();
        let error = describe(err);
        let dead = job.attempts >= job.max_attempts;
        let recorded = sqlx::query!(
            r#"
            UPDATE messaging.job SET last_error = $2, run_at = $3, dead_at = $4
            WHERE id = $1 AND version = $5 AND dead_at IS NULL
            "#,
            job.id,
            error,
            now + backoff(job.attempts),
            dead.then_some(now),
            job.version,
        )
        .execute(&self.pool)
        .await
        .map_err(AppError::internal)?
        .rows_affected();
        if recorded == 0 {
            tracing::warn!(
                queue = job.queue,
                error,
                "job failed after it was dead-lettered, rescheduled or cancelled; left as it is"
            );
        } else if dead {
            tracing::error!(
                queue = job.queue,
                attempts = job.attempts,
                error,
                "job dead-lettered"
            );
        } else {
            tracing::warn!(
                queue = job.queue,
                attempts = job.attempts,
                error,
                "job failed; will retry"
            );
        }
        Ok(())
    }

    /// A slow handler's eventual `complete` still deletes the dead letter. A
    /// deferred job rescheduled since it was claimed is the new job, which
    /// starts its attempts afresh, so it is left to run.
    async fn abandon(&self, job: &Claimed) -> AppResult<()> {
        let abandoned = sqlx::query!(
            r#"
            UPDATE messaging.job
            SET dead_at = $2, attempts = max_attempts, last_error = concat_ws(': ', $3::text, last_error)
            WHERE id = $1 AND version = $4
            "#,
            job.id,
            self.clock.now(),
            UNFINISHED,
            job.version,
        )
        .execute(&self.pool)
        .await
        .map_err(AppError::internal)?
        .rows_affected();
        if abandoned == 0 {
            tracing::warn!(
                queue = job.queue,
                "unfinished job rescheduled or cancelled since it was claimed; left as it is"
            );
        } else {
            tracing::error!(
                queue = job.queue,
                attempts = job.max_attempts,
                error = UNFINISHED,
                "job dead-lettered"
            );
        }
        Ok(())
    }
}

/// One run of `job`: a child of the span that published its event, so each
/// retry is a sibling in that trace; the root of a new trace when its envelope
/// names none. Its own root either way, never a child of the worker's poll.
fn job_span(job: &Claimed) -> Span {
    let span = tracing::info_span!(
        parent: None,
        "job",
        otel.kind = "consumer",
        otel.status_code = Empty,
        messaging.destination.name = job.queue,
        event_type = job.event_type,
        key = job.key,
        version = job.version,
        attempt = job.attempts,
    );
    crate::trace::continue_published(&span, &job.payload);
    span
}

/// 10s, doubling per attempt, at most an hour.
fn backoff(attempts: i32) -> TimeDelta {
    let exponent = attempts.saturating_sub(1).clamp(0, 9) as u32;
    TimeDelta::seconds(10 * 2_i64.pow(exponent)).min(TimeDelta::hours(1))
}

/// `AppError::Internal` displays only "internal error"; the job keeps its cause.
pub(super) fn describe(err: &AppError) -> String {
    match err {
        AppError::Internal(source) => source.to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_back_off_exponentially_up_to_an_hour() {
        assert_eq!(backoff(1), TimeDelta::seconds(10));
        assert_eq!(backoff(2), TimeDelta::seconds(20));
        assert_eq!(backoff(5), TimeDelta::seconds(160));
        assert_eq!(backoff(50), TimeDelta::hours(1));
    }
}
