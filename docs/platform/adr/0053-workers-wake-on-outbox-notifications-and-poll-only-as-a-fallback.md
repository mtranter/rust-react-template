# Workers wake on outbox notifications, and poll only as a fallback

A worker polls every `APP_WORKER_POLL_MS` (1 s by default) whether or not there is work (ADR 0013). On a quiet deployment that poll is most of the database's load: about 25 ms of CPU a second per worker. That is what stops a small instance, such as a db.t4g.micro per tenant, from banking CPU credits, and it is the cost that grows with tenant count when tenants share an instance. It also delays the first event after an idle spell by up to a poll.

**The outbox announces each commit, and a worker waits for that, not for a timer.** A statement-level `AFTER INSERT` trigger on `messaging.outbox` calls `pg_notify('messaging_outbox', '')`. A trigger, not Rust code, so every publisher is covered: requests, subscribers' cascades and migrations. Postgres delivers a notification only after its transaction commits, merges identical notifications within one transaction, and keeps them inside one database, so tenants sharing an instance never hear each other.

**Deferred jobs announce themselves too.** `PgDeferredJobs` writes a deferred job straight into `messaging.job` in the caller's transaction, with no outbox row, and may move an existing one's `run_at` earlier. Neither would wake a worker waiting on the outbox, or one that read the next due time before the commit. So a statement-level `AFTER INSERT OR UPDATE OF run_at` trigger on `messaging.job` notifies on the same channel. That also fires on the relay's own inserts and on each claim, which only wakes workers that are already draining, so it costs them an extra empty pass. Leaving `UPDATE` out would make a rescheduled deferral wait for the fallback.

**A notification says when to look, never what to run.** It carries no payload. A woken worker runs `run_until_idle()` as it does today: relay under `RELAY_LOCK` in `seq` order, backfill, schedule, then claim with the per-key `NOT EXISTS` and backfill gates and `FOR UPDATE SKIP LOCKED`. Ordering per key within a queue (ADR 0013) lives in those tables and queries, which this decision doesn't change, so it holds however often or seldom a worker wakes.

**The loop is listen, drain, wait.** Each worker holds one dedicated connection outside its pool and `LISTEN`s on it *before* its first drain, so a commit landing between a drain and the wait queues a notification, and the wait returns at once. It then waits for the first of:

- a notification: it drains any others queued, then drains the database;
- the next due time: the earliest `run_at` of a live job (`dead_at IS NULL`), or the earliest `next_at` in `messaging.schedule` where `retired_at IS NULL` (both indexed), so retries, backoffs, expired leases and schedules run on time with no notification;
- the fallback interval, `APP_WORKER_FALLBACK_MS` (60 s by default): this covers anything a notification missed;
- shutdown.

When the listener's connection drops and reconnects, notifications sent while it was down are lost, so the worker drains everything.

## Considered options

- **Keep polling, more slowly.** `APP_WORKER_POLL_MS=3000` cuts the idle cost by two thirds and adds up to 3 s of latency. That only trades one for the other.
- **Notify with the event's `seq` or key, and run just that.** This skips the single relay and the claim gates, so it runs work in the order commits arrive and breaks ordering per key. NOTIFY isn't durable, so a lost notification would lose the event too.
- **Logical replication or a WAL reader.** It is durable and ordered, but it needs a replication slot per deployment, and a slot left behind fills the disk. That is too much machinery to replace a timer.
- **A broker (SQS, Valkey streams).** It is a second store that the outbox would have to be kept consistent with, which is exactly what ADR 0011's transactional outbox avoids.
- **Notify only from the outbox.** Deferred jobs never touch the outbox, so a deferral due now, or brought forward, would wait for the fallback.

## Consequences

- An idle worker queries the database about once a minute instead of every second, and an event's first delivery starts within milliseconds of its commit.
- Each worker holds one more connection. It must connect directly: LISTEN doesn't survive a transaction-mode pooler (PgBouncer in transaction mode, or a pinned RDS Proxy).
- A commit that notifies takes a brief database-wide lock to queue its notification. That only matters at thousands of commits a second, far beyond expected load.
- `APP_WORKER_POLL_MS` is replaced by `APP_WORKER_FALLBACK_MS`. `drain()` and `run_until_idle()` are unchanged, so tests that drive a worker directly, and the delivery tests that prove ordering, still apply as they are.
- A schedule that `migrate` registers or changes notifies nothing. Its first slot runs within the fallback interval of falling due, at worst. That is acceptable for cron-style work, and `migrate` could notify if it isn't.
- New tests: a deferred job due now, written in a request's transaction, runs without the fallback; a commit between `LISTEN` and the first drain is delivered without the fallback; a dropped listener leads to a full drain; a failed job runs again at its `run_at` with no new commit.
