//! Ids are `well_known_id(MODULE, kind, sequence)` (ADR 0028); kind `1` is an application.

// Seeding wires a pool to a repository, like `di.rs`.
#![allow(clippy::disallowed_types)]

use crate::application::{ApplicationRepository, EventPublisher, Expected, Transactions, pending};
use crate::db::PgApplicationRepository;
use crate::domain::{Application, ApplicationEvent, ApplicationId, CreateApplication, Stage};
use app_db::{PgEventPublisher, PgTransactions};
use app_domain::{FixedClock, seed_time, well_known_id};
use app_error::AppResult;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Unique across modules; `make check-modules` enforces it.
pub const MODULE: u32 = 7;

pub const APPLICATION_ID_FIRST: ApplicationId =
    ApplicationId::from_uuid(well_known_id(MODULE, 1, 1));
pub const APPLICATION_ID_SECOND: ApplicationId =
    ApplicationId::from_uuid(well_known_id(MODULE, 1, 2));
pub const APPLICATION_ID_THIRD: ApplicationId =
    ApplicationId::from_uuid(well_known_id(MODULE, 1, 3));

/// `candidates`' seeded candidates (module 4) and `jobs`' seeded jobs
/// (module 5), named by id since a module never depends on another's core.
pub const CANDIDATE_ID_FIRST: Uuid = well_known_id(4, 1, 1);
pub const CANDIDATE_ID_SECOND: Uuid = well_known_id(4, 1, 2);
pub const JOB_ID_FIRST: Uuid = well_known_id(5, 1, 1);
pub const JOB_ID_SECOND: Uuid = well_known_id(5, 1, 2);

fn application(
    id: ApplicationId,
    candidate_id: Uuid,
    job_id: Uuid,
    stage: Stage,
    salary: Option<i64>,
    minutes: i64,
) -> Application {
    Application::create(
        id,
        CreateApplication {
            candidate_id,
            job_id,
            stage,
            salary,
        },
        seed_time(minutes),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn first_application() -> Application {
    application(
        APPLICATION_ID_FIRST,
        CANDIDATE_ID_FIRST,
        JOB_ID_FIRST,
        Stage::Interviewing,
        None,
        0,
    )
}

pub fn second_application() -> Application {
    application(
        APPLICATION_ID_SECOND,
        CANDIDATE_ID_SECOND,
        JOB_ID_FIRST,
        Stage::Sourced,
        None,
        1,
    )
}

pub fn third_application() -> Application {
    application(
        APPLICATION_ID_THIRD,
        CANDIDATE_ID_FIRST,
        JOB_ID_SECOND,
        Stage::Offer,
        Some(70_000),
        2,
    )
}

pub fn applications() -> Vec<Application> {
    vec![
        first_application(),
        second_application(),
        third_application(),
    ]
}

/// Saves only what's missing, so a deployed environment can re-run it on every
/// release without failing or undoing edits to seeded entities. Announces each
/// application it saves, as of when it was created, so a copy kept from the
/// topic has it too.
pub async fn standard(pool: &PgPool) -> AppResult<()> {
    let repo = PgApplicationRepository::new(pool.clone());
    let mut tx = PgTransactions::new(pool.clone()).begin().await?;
    for application in applications() {
        if repo.get(application.id()).await?.is_none() {
            let version = repo.save(&mut tx, &application, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(application.created_at())))
                .publish(
                    &mut tx,
                    pending(&application, version, ApplicationEvent::Created),
                )
                .await?;
        }
    }
    tx.commit().await
}
