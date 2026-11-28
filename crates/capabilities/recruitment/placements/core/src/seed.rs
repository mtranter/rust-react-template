//! Ids are `well_known_id(MODULE, kind, sequence)` (ADR 0028); kind `1` is a
//! placement, kind `2` the application it was made from.

// Seeding wires a pool to a repository, like `di.rs`.
#![allow(clippy::disallowed_types)]

use crate::application::{EventPublisher, Expected, PlacementRepository, Transactions, pending};
use crate::db::PgPlacementRepository;
use crate::domain::{MakePlacement, Placement, PlacementEvent, PlacementId, PlacementTerms};
use app_db::{PgEventPublisher, PgTransactions};
use app_domain::{FixedClock, seed_time, well_known_id};
use app_error::AppResult;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Unique across modules; `make check-modules` enforces it.
pub const MODULE: u32 = 9;

pub const PLACEMENT_ID_FIRST: PlacementId = PlacementId::from_uuid(well_known_id(MODULE, 1, 1));
/// An application placed before the pipeline's seeds: none of them is placed.
pub const APPLICATION_ID_FIRST: Uuid = well_known_id(MODULE, 2, 1);

/// `candidates`' second seeded candidate, `jobs`' first seeded job and its
/// client, `clients`' first (fee 2000), named by id since a module never
/// depends on another's core.
pub const CANDIDATE_ID: Uuid = well_known_id(4, 1, 2);
pub const JOB_ID: Uuid = well_known_id(5, 1, 1);
pub const CLIENT_ID: Uuid = well_known_id(3, 1, 1);

pub fn first_placement() -> Placement {
    let placed_at = seed_time(0);
    Placement::make(
        PLACEMENT_ID_FIRST,
        MakePlacement {
            terms: PlacementTerms {
                application_id: APPLICATION_ID_FIRST,
                candidate_id: CANDIDATE_ID,
                job_id: JOB_ID,
                client_id: CLIENT_ID,
                salary: 90_000,
                fee_basis_points: 2000,
                placed_on: placed_at.date_naive(),
            },
        },
        placed_at,
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn placements() -> Vec<Placement> {
    vec![first_placement()]
}

/// Saves only what's missing, so a deployed environment can re-run it on every
/// release without failing or undoing edits to seeded entities. Announces each
/// placement it saves, as of when it was made.
pub async fn standard(pool: &PgPool) -> AppResult<()> {
    let repo = PgPlacementRepository::new(pool.clone());
    let mut tx = PgTransactions::new(pool.clone()).begin().await?;
    for placement in placements() {
        if repo.get(placement.id()).await?.is_none() {
            let version = repo.save(&mut tx, &placement, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(placement.created_at())))
                .publish(&mut tx, pending(&placement, version, PlacementEvent::Made))
                .await?;
        }
    }
    tx.commit().await
}
