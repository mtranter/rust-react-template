//! Ids are `well_known_id(MODULE, kind, sequence)` (ADR 0028); kind `1` is a job.

// Seeding wires a pool to a repository, like `di.rs`.
#![allow(clippy::disallowed_types)]

use crate::application::{EventPublisher, Expected, JobRepository, Transactions, pending};
use crate::db::PgJobRepository;
use crate::domain::{Job, JobDetails, JobEvent, JobId, JobStatus, OpenJob, Workplace};
use app_db::{PgEventPublisher, PgTransactions};
use app_domain::{FixedClock, seed_time, well_known_id};
use app_error::AppResult;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Unique across modules; `make check-modules` enforces it.
pub const MODULE: u32 = 5;

pub const JOB_ID_FIRST: JobId = JobId::from_uuid(well_known_id(MODULE, 1, 1));
pub const JOB_ID_SECOND: JobId = JobId::from_uuid(well_known_id(MODULE, 1, 2));

/// `clients`' seeded clients (its `seed::CLIENT_ID_FIRST`, `_SECOND`: module
/// 3), named by id since a module never depends on another's core.
pub const CLIENT_ID_FIRST: Uuid = well_known_id(3, 1, 1);
pub const CLIENT_ID_SECOND: Uuid = well_known_id(3, 1, 2);

pub fn first_job() -> Job {
    Job::open(
        JOB_ID_FIRST,
        OpenJob {
            details: JobDetails {
                client_id: CLIENT_ID_FIRST,
                title: "Senior Rust Engineer".into(),
                description: "Backend payments platform.".into(),
                required_skills: vec!["Rust".into(), "Postgres".into()],
                salary_min: Some(90_000),
                salary_max: Some(120_000),
                location: "London".into(),
                workplace: Workplace::Hybrid,
                status: JobStatus::Open,
            },
        },
        seed_time(0),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn second_job() -> Job {
    Job::open(
        JOB_ID_SECOND,
        OpenJob {
            details: JobDetails {
                client_id: CLIENT_ID_SECOND,
                title: "Frontend Developer".into(),
                description: String::new(),
                required_skills: vec!["TypeScript".into(), "React".into()],
                salary_min: Some(60_000),
                salary_max: Some(75_000),
                location: "Remote".into(),
                workplace: Workplace::Remote,
                status: JobStatus::OnHold,
            },
        },
        seed_time(1),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn jobs() -> Vec<Job> {
    vec![first_job(), second_job()]
}

/// Saves only what's missing, so a deployed environment can re-run it on every
/// release without failing or undoing edits to seeded entities. Announces each
/// job it saves, as of when it was opened, so a copy kept from the topic has it too.
pub async fn standard(pool: &PgPool) -> AppResult<()> {
    let repo = PgJobRepository::new(pool.clone());
    let mut tx = PgTransactions::new(pool.clone()).begin().await?;
    for job in jobs() {
        if repo.get(job.id()).await?.is_none() {
            let version = repo.save(&mut tx, &job, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(job.created_at())))
                .publish(&mut tx, pending(&job, version, JobEvent::Opened))
                .await?;
        }
    }
    tx.commit().await
}
