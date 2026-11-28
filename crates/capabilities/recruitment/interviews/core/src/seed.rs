//! Ids are `well_known_id(MODULE, kind, sequence)` (ADR 0028); kind `1` is an interview.

// Seeding wires a pool to a repository, like `di.rs`.
#![allow(clippy::disallowed_types)]

use crate::application::{EventPublisher, Expected, InterviewRepository, Transactions, pending};
use crate::db::PgInterviewRepository;
use crate::domain::InterviewOutcome;
use crate::domain::{
    Interview, InterviewEvent, InterviewId, InterviewKind, RecordOutcome, ScheduleInterview, Slot,
};
use app_db::{PgEventPublisher, PgTransactions};
use app_domain::{FixedClock, seed_time, well_known_id};
use app_error::AppResult;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Unique across modules; `make check-modules` enforces it.
pub const MODULE: u32 = 8;

/// Pipeline's seeded applications (its `MODULE` 7, kind 1), by value: a module
/// never depends on another's core.
pub const APPLICATION_FIRST: Uuid = well_known_id(7, 1, 1);
pub const APPLICATION_SECOND: Uuid = well_known_id(7, 1, 2);

pub const INTERVIEW_ID_FIRST: InterviewId = InterviewId::from_uuid(well_known_id(MODULE, 1, 1));
pub const INTERVIEW_ID_SECOND: InterviewId = InterviewId::from_uuid(well_known_id(MODULE, 1, 2));

fn interview(
    id: InterviewId,
    application_id: Uuid,
    kind: InterviewKind,
    minutes: i64,
) -> Interview {
    Interview::schedule(
        id,
        ScheduleInterview {
            application_id,
            slot: Slot {
                kind,
                scheduled_at: seed_time(minutes + 3 * 24 * 60),
                duration_minutes: 45,
                interviewers: vec!["Hiring manager".into()],
                location: "https://meet.example/interview".into(),
            },
        },
        seed_time(minutes),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn first_interview() -> Interview {
    let mut first = interview(
        INTERVIEW_ID_FIRST,
        APPLICATION_FIRST,
        InterviewKind::Video,
        0,
    );
    let _ = first
        .record_outcome(RecordOutcome {
            interview_id: INTERVIEW_ID_FIRST,
            outcome: InterviewOutcome::Passed,
            feedback: "Strong systems design; move to final.".into(),
        })
        .expect("seed data satisfies the domain's invariants");
    first
}

pub fn second_interview() -> Interview {
    interview(
        INTERVIEW_ID_SECOND,
        APPLICATION_SECOND,
        InterviewKind::Phone,
        1,
    )
}

pub fn interviews() -> Vec<Interview> {
    vec![first_interview(), second_interview()]
}

/// Saves only what's missing, so a deployed environment can re-run it on every
/// release without failing or undoing edits to seeded entities. Announces each
/// interview it saves, as of when it was created, so a copy kept from the topic
/// has it too.
pub async fn standard(pool: &PgPool) -> AppResult<()> {
    let repo = PgInterviewRepository::new(pool.clone());
    let mut tx = PgTransactions::new(pool.clone()).begin().await?;
    for interview in interviews() {
        if repo.get(interview.id()).await?.is_none() {
            let version = repo.save(&mut tx, &interview, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(interview.created_at())))
                .publish(
                    &mut tx,
                    pending(&interview, version, InterviewEvent::Scheduled),
                )
                .await?;
        }
    }
    tx.commit().await
}
