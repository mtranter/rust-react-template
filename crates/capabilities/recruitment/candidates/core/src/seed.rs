//! Ids are `well_known_id(MODULE, kind, sequence)` (ADR 0028); kind `1` is a candidate.

// Seeding wires a pool to a repository, like `di.rs`.
#![allow(clippy::disallowed_types)]

use crate::application::{CandidateRepository, EventPublisher, Expected, Transactions, pending};
use crate::db::PgCandidateRepository;
use crate::domain::{
    Candidate, CandidateEvent, CandidateId, CandidateProfile, CandidateStatus, RegisterCandidate,
    RemotePreference, Seniority,
};
use app_db::{PgEventPublisher, PgTransactions};
use app_domain::{FixedClock, seed_time, well_known_id};
use app_error::AppResult;
use sqlx::PgPool;
use std::sync::Arc;

/// Unique across modules; `make check-modules` enforces it.
pub const MODULE: u32 = 4;

pub const CANDIDATE_ID_FIRST: CandidateId = CandidateId::from_uuid(well_known_id(MODULE, 1, 1));
pub const CANDIDATE_ID_SECOND: CandidateId = CandidateId::from_uuid(well_known_id(MODULE, 1, 2));
pub const CANDIDATE_ID_THIRD: CandidateId = CandidateId::from_uuid(well_known_id(MODULE, 1, 3));

fn candidate(id: CandidateId, profile: CandidateProfile, minutes: i64) -> Candidate {
    Candidate::register(id, RegisterCandidate { profile }, seed_time(minutes))
        .expect("seed data satisfies the domain's invariants")
        .0
}

fn skills(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

pub fn first_candidate() -> Candidate {
    candidate(
        CANDIDATE_ID_FIRST,
        CandidateProfile {
            name: "Ada Lovelace".into(),
            email: Some("ada@example.com".into()),
            skills: skills(&["Rust", "PostgreSQL", "Kafka"]),
            seniority: Seniority::Senior,
            location: "London, UK".into(),
            remote_preference: RemotePreference::Remote,
            salary_expectation: Some(95_000),
            status: CandidateStatus::Active,
            notes: "Prefers backend platform work.".into(),
        },
        0,
    )
}

pub fn second_candidate() -> Candidate {
    candidate(
        CANDIDATE_ID_SECOND,
        CandidateProfile {
            name: "Grace Hopper".into(),
            email: Some("grace@example.com".into()),
            skills: skills(&["TypeScript", "React", "Node.js"]),
            seniority: Seniority::Lead,
            location: "Berlin".into(),
            remote_preference: RemotePreference::Hybrid,
            salary_expectation: Some(110_000),
            status: CandidateStatus::Passive,
            notes: String::new(),
        },
        1,
    )
}

pub fn third_candidate() -> Candidate {
    candidate(
        CANDIDATE_ID_THIRD,
        CandidateProfile {
            name: "Linus Pauling".into(),
            email: None,
            skills: skills(&["Python", "Django"]),
            seniority: Seniority::Junior,
            location: "Manchester, UK".into(),
            remote_preference: RemotePreference::Onsite,
            salary_expectation: Some(40_000),
            status: CandidateStatus::Active,
            notes: String::new(),
        },
        2,
    )
}

pub fn candidates() -> Vec<Candidate> {
    vec![first_candidate(), second_candidate(), third_candidate()]
}

/// Saves only what's missing, so a deployed environment can re-run it on every
/// release without failing or undoing edits to seeded entities. Announces each
/// candidate it saves, as of when it was created, so a copy kept from the topic
/// has it too.
pub async fn standard(pool: &PgPool) -> AppResult<()> {
    let repo = PgCandidateRepository::new(pool.clone());
    let mut tx = PgTransactions::new(pool.clone()).begin().await?;
    for candidate in candidates() {
        if repo.get(candidate.id()).await?.is_none() {
            let version = repo.save(&mut tx, &candidate, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(candidate.created_at())))
                .publish(
                    &mut tx,
                    pending(&candidate, version, CandidateEvent::Registered),
                )
                .await?;
        }
    }
    tx.commit().await
}
