//! Delivers what units of work leave in `messaging` (ADR 0013): the relay copies
//! each outbox event into one delivery per subscriber, a row of `messaging.job`,
//! then each runs in its own transaction, with retries and dead-lettering, in
//! order per key within each queue. Any number of workers can run against one
//! database: one relays at a time, every claim skips rows another worker holds,
//! and a worker claims only the subscriptions its own handlers can decode, so
//! builds can differ during a rolling deploy. Workers also copy each new
//! `earliest` subscription's backfill into its queue, a chunk at a time, and
//! turn each schedule's slot that falls due into a job.

mod backfill;
mod compaction;
mod inspect;
mod jobs;
mod relay;
mod schedule;

use crate::cron::Cron;
use crate::figures::{Attempts, Figures, FiguresReader};
use crate::schedules::parse_schedules;
use crate::unit_of_work::{begin, conn};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use app_events::{EnvelopeOf, Event, Topic};
use app_persistence::{Handlers, MAX_ATTEMPTS, Slot};
use chrono::{DateTime, TimeDelta, Utc};
use jobs::describe;
use serde_json::Value;
use sqlx::PgPool;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::field::Empty;
use tracing::{Instrument, Span};

/// How long a claimed job is hidden from other workers. A handler that runs
/// longer may run twice at once, but only one run's database writes commit;
/// its effects outside the database, such as mail, can happen twice, which is
/// one reason subscribers stay idempotent. One whose worker dies runs again
/// after it. Each worker judges it by its own clock, so workers' clocks must
/// agree to well within it: the `worker` binary refuses to start, and skips
/// compaction, while its clock is more than [`CLOCK_REFUSED`] from the
/// database's ([`Worker::check_clock`]).
const LEASE: TimeDelta = TimeDelta::minutes(5);
/// Two workers each within this of the database's clock are within twice it
/// of each other, well inside the [`LEASE`].
const CLOCK_REFUSED: TimeDelta = TimeDelta::minutes(1);
/// Seconds, not milliseconds: the query's round trip adds to the measured
/// difference.
const CLOCK_WARNED: TimeDelta = TimeDelta::seconds(5);
const RELAY_BATCH: i64 = 100;
/// Each its own transaction, so a compaction never holds the outbox for long.
const COMPACT_BATCH: i64 = 1000;
/// The advisory lock only one relay holds at a time: `"relay"` in ASCII.
/// `messaging.retire` (migration 0009) takes it too, as 491327873401.
pub(crate) const RELAY_LOCK: i64 = 0x72_656c_6179;
const UNFINISHED: &str =
    "no attempt finished: its worker stopped or outran the lease on the last one";

pub struct Worker {
    pool: PgPool,
    clock: Arc<dyn Clock>,
    handlers: Arc<Handlers>,
    compact_every: TimeDelta,
    backfill_chunk: i64,
    checks_clock_before_compacting: bool,
    /// By the worker's clock; in memory only, so a restarted worker compacts
    /// at its first poll.
    last_compacted: Mutex<Option<DateTime<Utc>>>,
    figures: FiguresReader,
    attempts: Attempts,
}

/// A delivery that ran out of attempts; the later versions of its key run past
/// it. Rerun one by clearing its `dead_at` and `attempts` in `messaging.job`:
/// it then runs after any later versions already handled, out of order, which
/// is why a subscriber keeping a copy of state compares versions (ADR 0013).
#[derive(Debug, Clone, PartialEq)]
pub struct DeadLetter {
    pub queue: String,
    pub payload: Value,
    pub attempts: i32,
    pub last_error: Option<String>,
}

struct Claimed {
    id: i64,
    queue: String,
    event_type: String,
    key: String,
    version: i64,
    payload: Value,
    attempts: i32,
    max_attempts: i32,
}

impl Worker {
    pub fn new(pool: PgPool, clock: Arc<dyn Clock>, handlers: Handlers) -> Self {
        Self {
            figures: FiguresReader::new(pool.clone()),
            attempts: Attempts::new(),
            pool,
            clock,
            handlers: Arc::new(handlers),
            compact_every: Self::COMPACT_EVERY,
            backfill_chunk: Self::BACKFILL_CHUNK,
            checks_clock_before_compacting: false,
            last_compacted: Mutex::new(None),
        }
    }

    /// [`compact_if_due`](Self::compact_if_due) refuses to compact while
    /// [`check_clock`](Self::check_clock) fails, since compaction can't be
    /// undone. Off unless asked for: a test driving time itself keeps a clock
    /// far from the database's.
    pub fn checking_its_clock(self) -> Self {
        Self {
            checks_clock_before_compacting: true,
            ..self
        }
    }

    /// How often a worker compacts unless told otherwise.
    pub const COMPACT_EVERY: TimeDelta = TimeDelta::hours(1);

    /// How often [`compact_if_due`](Self::compact_if_due) compacts.
    pub fn compacting_every(self, every: TimeDelta) -> Self {
        Self {
            compact_every: every,
            ..self
        }
    }

    /// How many events a worker copies per transaction of a backfill unless
    /// told otherwise: each chunk is its own transaction, so a backfill never
    /// holds anything for long.
    pub const BACKFILL_CHUNK: i64 = 1000;

    /// How many events each transaction of [`backfill`](Self::backfill) copies.
    pub fn backfilling_in_chunks_of(self, events: i64) -> Self {
        assert!(events > 0, "a backfill chunk copies at least one event");
        Self {
            backfill_chunk: events,
            ..self
        }
    }

    /// Polls every `interval` until `shutdown` resolves, compacting the
    /// outbox after each poll that it's due, and meanwhile reads the delivery
    /// figures every [`FIGURES_EVERY`](Self::FIGURES_EVERY) while it is the
    /// worker that reads them. Refuses to start unless
    /// [`check_subscriptions`](Self::check_subscriptions) and
    /// [`check_schedules`](Self::check_schedules) pass; after that, a failure
    /// to reach the database is logged and retried at the next poll.
    pub async fn run(
        &self,
        interval: Duration,
        shutdown: impl Future<Output = ()>,
    ) -> AppResult<()> {
        self.check_subscriptions().await?;
        self.check_schedules().await?;
        tokio::pin!(shutdown);
        let polling = async {
            loop {
                if let Err(err) = self.run_until_idle().await {
                    tracing::error!(error = %describe(&err), "worker poll failed");
                }
                if let Err(err) = self.compact_if_due().await {
                    tracing::error!(error = %describe(&err), "outbox compaction failed");
                }
                tokio::select! {
                    _ = &mut shutdown => return,
                    _ = tokio::time::sleep(interval) => {}
                }
            }
        };
        // Beside the polling rather than after each poll, so a long backlog
        // doesn't hold the figures back; dropped mid-read at shutdown.
        let reading = async {
            let mut every = tokio::time::interval(Self::FIGURES_EVERY);
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                every.tick().await;
                if let Err(err) = self.read_figures().await {
                    tracing::error!(error = %describe(&err), "reading the delivery figures failed");
                }
            }
        };
        tokio::select! {
            () = polling => {}
            () = reading => {}
        }
        Ok(())
    }

    /// How often [`run`](Self::run) reads the delivery figures.
    pub const FIGURES_EVERY: Duration = Duration::from_secs(15);

    /// Reads the delivery figures the worker exports as gauges: each queue's
    /// due, waiting and dead jobs and the age of its oldest due one, the
    /// relay's undispatched events and the age of the oldest, and each
    /// backfill's events still to copy, ages by the worker's clock. Only one
    /// worker at a time reads them, the first to call this, for as long as
    /// it lives and its database connection holds; any other gets `None` and
    /// exports nothing. A failure exports nothing until a later read
    /// succeeds, and lets another worker take over.
    pub async fn read_figures(&self) -> AppResult<Option<Figures>> {
        self.figures.read(self.clock.now()).await
    }

    /// [`run`](Self::run)'s poll, once: relays, backfills and runs until
    /// nothing is due by the worker's clock, compacts if due, and returns, so
    /// an external timer can drive the worker instead. With a `budget`, it
    /// returns once that is spent, dropping what is in flight as a stopped
    /// worker would: a handler's writes roll back and its job runs again after
    /// its lease. Unlike `run`, a failure to reach the database is returned;
    /// failed jobs are retried and dead-lettered as usual, and aren't.
    pub async fn drain(&self, budget: Option<Duration>) -> AppResult<()> {
        self.check_subscriptions().await?;
        self.check_schedules().await?;
        let pass = async {
            self.run_until_idle().await?;
            if let Err(err) = self.compact_if_due().await {
                tracing::error!(error = %describe(&err), "outbox compaction failed");
            }
            Ok(())
        };
        let Some(budget) = budget else {
            return pass.await;
        };
        tokio::time::timeout(budget, pass)
            .await
            .unwrap_or_else(|_| {
                tracing::info!(?budget, "drain stopped: its budget is spent");
                Ok(())
            })
    }

    /// Fails unless `migrate` registered every subscription this worker serves,
    /// under the same topic; one retired since still runs its pending jobs.
    /// Warns of each live subscription it doesn't serve: one another build's
    /// workers must run.
    pub async fn check_subscriptions(&self) -> AppResult<()> {
        let registered = sqlx::query!(
            r#"
            SELECT queue, event_type, topic, retired_at IS NOT NULL AS "retired!"
            FROM messaging.subscription
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::internal)?;
        let own: Vec<_> = self.handlers.subscriptions().collect();
        for s in &own {
            let found = registered
                .iter()
                .find(|r| r.queue == s.queue && r.event_type == s.event_type);
            match found {
                None => {
                    return Err(AppError::internal(Unregistered {
                        queue: s.queue,
                        event_type: s.event_type,
                    }));
                }
                Some(r) if r.topic != s.topic => {
                    return Err(AppError::internal(OtherTopic {
                        queue: s.queue,
                        registered: r.topic.clone(),
                        served: s.topic,
                    }));
                }
                Some(_) => {}
            }
        }
        for r in registered.iter().filter(|r| !r.retired) {
            if !own
                .iter()
                .any(|s| s.queue == r.queue && s.event_type == r.event_type)
            {
                tracing::warn!(
                    queue = r.queue,
                    event_type = r.event_type,
                    "a live subscription this worker doesn't serve"
                );
            }
        }
        Ok(())
    }

    /// Fails on a schedule this worker runs whose expression doesn't parse,
    /// naming it, or that `migrate` hasn't registered.
    pub async fn check_schedules(&self) -> AppResult<()> {
        let own = parse_schedules(&self.handlers).map_err(AppError::internal)?;
        let registered = sqlx::query_scalar!("SELECT name FROM messaging.schedule")
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;
        match own
            .iter()
            .find(|(s, _)| !registered.iter().any(|r| r == s.name))
        {
            Some((s, _)) => Err(AppError::internal(UnregisteredSchedule(s.name))),
            None => Ok(()),
        }
    }

    /// Fails when this worker's clock is more than [`CLOCK_REFUSED`] from the
    /// database's, and warns past [`CLOCK_WARNED`]. Not part of
    /// [`run`](Self::run): a test driving time itself must be able to skip it.
    pub async fn check_clock(&self) -> AppResult<()> {
        // `clock_timestamp()`, not `now()`, which is when the transaction began.
        let database = sqlx::query_scalar!(r#"SELECT clock_timestamp() AS "now!""#)
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::internal)?;
        let worker = self.clock.now();
        let skew = worker.signed_duration_since(database).abs();
        if skew > CLOCK_REFUSED {
            return Err(AppError::internal(ClockSkew { worker, database }));
        }
        if skew > CLOCK_WARNED {
            tracing::warn!(
                worker = %worker,
                database = %database,
                skew_ms = skew.num_milliseconds(),
                "this worker's clock is drifting from the database's"
            );
        }
        Ok(())
    }

    /// Relays, backfills, schedules and runs until nothing is due by the
    /// worker's clock, including whatever the handlers publish. A failed
    /// delivery backs off past `now`, so this returns rather than retrying it.
    pub async fn run_until_idle(&self) -> AppResult<()> {
        loop {
            let relayed = self.relay().await?;
            let backfilled = self.backfill().await?;
            let scheduled = self.schedule().await?;
            let mut ran = false;
            while self.run_next().await? {
                ran = true;
            }
            if relayed == 0 && backfilled == 0 && scheduled == 0 && !ran {
                return Ok(());
            }
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("`{queue}` isn't subscribed to `{event_type}`: run `migrate` with this build first")]
struct Unregistered {
    queue: &'static str,
    event_type: &'static str,
}

#[derive(Debug, thiserror::Error)]
#[error("the schedule `{0}` isn't registered: run `migrate` with this build first")]
struct UnregisteredSchedule(&'static str);

#[derive(Debug, thiserror::Error)]
#[error("`{queue}` is registered to the topic `{registered}`, but this build serves `{served}`")]
struct OtherTopic {
    queue: &'static str,
    registered: String,
    served: &'static str,
}

#[derive(Debug, thiserror::Error)]
#[error(
    "this worker's clock reads {worker}, {} the database's {database}: fix its time sync",
    apart(*worker - *database)
)]
struct ClockSkew {
    worker: DateTime<Utc>,
    database: DateTime<Utc>,
}

fn apart(skew: TimeDelta) -> String {
    let side = if skew > TimeDelta::zero() {
        "ahead of"
    } else {
        "behind"
    };
    format!("{}s {side}", skew.num_seconds().abs())
}
