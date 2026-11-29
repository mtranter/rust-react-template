use super::*;

impl Worker {
    /// Turns each registered schedule whose next slot has passed by the
    /// worker's clock into one job, due now, for the last slot it missed, and
    /// moves its next slot past now: after downtime spanning several slots it
    /// runs once. A schedule with a run still pending or running (its job
    /// unfinished, or backing off) skips the slot, logged. Returns how many
    /// jobs it created. Any worker schedules any schedule, as any relays any
    /// event, by the expression `migrate` registered; two never create one
    /// slot twice, since each takes the schedule's row before moving it on.
    pub async fn schedule(&self) -> AppResult<usize> {
        let now = self.clock.now();
        let mut tx = self.pool.begin().await.map_err(AppError::internal)?;
        let due = sqlx::query!(
            r#"
            SELECT name, cron, next_at FROM messaging.schedule
            WHERE next_at <= $1 AND retired_at IS NULL
            ORDER BY next_at, name
            FOR UPDATE SKIP LOCKED
            "#,
            now,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(AppError::internal)?;
        if due.is_empty() {
            return Ok(0);
        }
        let span = tracing::info_span!("schedule_slots", schedules = due.len(), jobs = Empty);
        async move {
            let mut created = 0;
            for schedule in due {
                let cron = match schedule.cron.parse::<Cron>() {
                    Ok(cron) => cron,
                    Err(err) => {
                        tracing::error!(schedule = schedule.name, error = %err, "schedule left unrun");
                        continue;
                    }
                };
                let Some(next_at) = cron.next_after(now) else {
                    tracing::error!(schedule = schedule.name, "schedule never falls due again");
                    continue;
                };
                let slot = cron.last_until(schedule.next_at, now);
                let payload = serde_json::to_value(Slot { slot }).map_err(AppError::internal)?;
                let inserted = sqlx::query!(
                    r#"
                    INSERT INTO messaging.job
                        (queue, event_type, key, version, payload, outbox_seq, run_at,
                         max_attempts, created_at, deferred)
                    VALUES ($1, $1, $1, 1, $2, 0, $3, $4, $3, true)
                    ON CONFLICT (queue, key) WHERE deferred AND dead_at IS NULL DO NOTHING
                    "#,
                    schedule.name,
                    payload,
                    now,
                    MAX_ATTEMPTS,
                )
                .execute(&mut *tx)
                .await
                .map_err(AppError::internal)?
                .rows_affected()
                    == 1;
                if inserted {
                    created += 1;
                } else {
                    tracing::warn!(
                        schedule = schedule.name,
                        %slot,
                        "slot skipped: the schedule's previous run is still pending or running"
                    );
                }
                sqlx::query!(
                    "UPDATE messaging.schedule SET next_at = $2 WHERE name = $1",
                    schedule.name,
                    next_at,
                )
                .execute(&mut *tx)
                .await
                .map_err(AppError::internal)?;
            }
            tx.commit().await.map_err(AppError::internal)?;
            Span::current().record("jobs", created);
            Ok(created)
        }
        .instrument(span)
        .await
    }
}
