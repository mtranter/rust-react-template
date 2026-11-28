//! Ids are `well_known_id(MODULE, kind, sequence)` (ADR 0028); kind `1` is an
//! activity, `2` a task, `3` a lead. Subjects are the candidates' and clients'
//! seeded ids, as plain uuids (no dependency on their crates).

// Seeding wires a pool to a repository, like `di.rs`.
#![allow(clippy::disallowed_types)]

use crate::application::{
    ActivityRepository, EventPublisher, Expected, LeadRepository, TaskRepository, Transactions,
    activity_pending, lead_pending, task_pending,
};
use crate::db::{PgActivityRepository, PgLeadRepository, PgTaskRepository};
use crate::domain::{
    Activity, ActivityDetails, ActivityEvent, ActivityId, ActivityKind, Lead, LeadDetails,
    LeadEvent, LeadId, LeadStage, Subject, SubjectKind, Task, TaskDetails, TaskEvent, TaskId,
};
use app_db::{PgEventPublisher, PgTransactions};
use app_domain::{FixedClock, seed_time, well_known_id};
use app_error::AppResult;
use sqlx::PgPool;
use std::sync::Arc;

/// Unique across modules; `make check-modules` enforces it.
pub const MODULE: u32 = 6;

/// The subject `make dev` signs in as (frontend/vite.config.ts).
pub const OWNER: &str = "00000001-0001-0000-0000-000000000001";

pub const ACTIVITY_ID_FIRST: ActivityId = ActivityId::from_uuid(well_known_id(MODULE, 1, 1));
pub const ACTIVITY_ID_SECOND: ActivityId = ActivityId::from_uuid(well_known_id(MODULE, 1, 2));
pub const TASK_ID_FIRST: TaskId = TaskId::from_uuid(well_known_id(MODULE, 2, 1));
pub const LEAD_ID_FIRST: LeadId = LeadId::from_uuid(well_known_id(MODULE, 3, 1));
pub const LEAD_ID_SECOND: LeadId = LeadId::from_uuid(well_known_id(MODULE, 3, 2));

/// `candidates`' first seeded candidate (MODULE 4, kind 1).
pub fn candidate() -> Subject {
    Subject::restore(SubjectKind::Candidate, well_known_id(4, 1, 1), None)
}

/// `clients`' first seeded client's first contact (MODULE 3, kind 2).
pub fn contact() -> Subject {
    Subject::restore(
        SubjectKind::Contact,
        well_known_id(3, 2, 1),
        Some(well_known_id(3, 1, 1)),
    )
}

pub fn first_activity() -> Activity {
    Activity::log(
        ACTIVITY_ID_FIRST,
        candidate(),
        ActivityDetails {
            kind: ActivityKind::Call,
            summary: "Intro call: open to fintech roles".into(),
            body: String::new(),
            occurred_at: seed_time(0),
        },
        OWNER.into(),
        seed_time(0),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn second_activity() -> Activity {
    Activity::log(
        ACTIVITY_ID_SECOND,
        contact(),
        ActivityDetails {
            kind: ActivityKind::Meeting,
            summary: "Quarterly hiring plan review".into(),
            body: String::new(),
            occurred_at: seed_time(1),
        },
        OWNER.into(),
        seed_time(1),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn activities() -> Vec<Activity> {
    vec![first_activity(), second_activity()]
}

pub fn first_task() -> Task {
    Task::create(
        TASK_ID_FIRST,
        TaskDetails {
            title: "Send Ada the role spec".into(),
            notes: String::new(),
            due_on: seed_time(0).date_naive(),
            owner: OWNER.into(),
            subject: Some(candidate()),
        },
        seed_time(2),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn tasks() -> Vec<Task> {
    vec![first_task()]
}

fn lead(id: LeadId, company: &str, value: i64, minutes: i64) -> Lead {
    Lead::open(
        id,
        LeadDetails {
            company: company.into(),
            contact_name: Some("Pat Prospect".into()),
            contact_email: None,
            estimated_value: Some(value),
            owner: OWNER.into(),
            notes: String::new(),
        },
        seed_time(minutes),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn first_lead() -> Lead {
    lead(LEAD_ID_FIRST, "Globex", 25_000, 3)
}

/// Already at `meeting`; announced as opened only, as of its state now.
pub fn second_lead() -> Lead {
    let mut lead = lead(LEAD_ID_SECOND, "Initech", 18_000, 4);
    let _ = lead.move_to(LeadStage::Meeting);
    lead
}

pub fn leads() -> Vec<Lead> {
    vec![first_lead(), second_lead()]
}

/// Saves only what's missing, so a deployed environment can re-run it on every
/// release without failing or undoing edits to seeded records. Announces each
/// record it saves, as of when it was made. Its tasks get no `TaskDue` job.
pub async fn standard(pool: &PgPool) -> AppResult<()> {
    let activities = PgActivityRepository::new(pool.clone());
    let task_repo = PgTaskRepository::new(pool.clone());
    let lead_repo = PgLeadRepository::new(pool.clone());
    let mut tx = PgTransactions::new(pool.clone()).begin().await?;
    for a in activities_seed() {
        if activities.get(a.id()).await?.is_none() {
            let version = activities.save(&mut tx, &a, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(a.created_at())))
                .publish(
                    &mut tx,
                    activity_pending(&a, version, ActivityEvent::Logged),
                )
                .await?;
        }
    }
    for t in tasks() {
        if tasks_get(&task_repo, &t).await? {
            let version = task_repo.save(&mut tx, &t, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(t.created_at())))
                .publish(&mut tx, task_pending(&t, version, TaskEvent::Created))
                .await?;
        }
    }
    for l in leads() {
        if lead_repo.get(l.id()).await?.is_none() {
            let version = lead_repo.save(&mut tx, &l, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(l.created_at())))
                .publish(&mut tx, lead_pending(&l, version, LeadEvent::Opened))
                .await?;
        }
    }
    tx.commit().await
}

fn activities_seed() -> Vec<Activity> {
    activities()
}

async fn tasks_get(repo: &PgTaskRepository, task: &Task) -> AppResult<bool> {
    Ok(repo.get(task.id()).await?.is_none())
}
