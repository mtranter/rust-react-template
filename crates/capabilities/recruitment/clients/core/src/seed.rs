//! Ids are `well_known_id(MODULE, kind, sequence)` (ADR 0028); kind `1` is a
//! client, kind `2` a contact.

// Seeding wires a pool to a repository, like `di.rs`.
#![allow(clippy::disallowed_types)]

use crate::application::{ClientRepository, EventPublisher, Expected, Transactions, pending};
use crate::db::PgClientRepository;
use crate::domain::{
    Client, ClientDetails, ClientEvent, ClientId, ClientStatus, ContactDetails, ContactId,
    CreateClient,
};
use app_db::{PgEventPublisher, PgTransactions};
use app_domain::{FixedClock, seed_time, well_known_id};
use app_error::AppResult;
use sqlx::PgPool;
use std::sync::Arc;

/// Unique across modules; `make check-modules` enforces it.
pub const MODULE: u32 = 3;

pub const CLIENT_ID_FIRST: ClientId = ClientId::from_uuid(well_known_id(MODULE, 1, 1));
pub const CLIENT_ID_SECOND: ClientId = ClientId::from_uuid(well_known_id(MODULE, 1, 2));
pub const CONTACT_ID_FIRST: ContactId = ContactId::from_uuid(well_known_id(MODULE, 2, 1));

/// The subject `make dev` signs in as (frontend/vite.config.ts).
pub const OWNER: &str = "00000001-0001-0000-0000-000000000001";

pub fn first_client() -> Client {
    Client::create(
        CLIENT_ID_FIRST,
        CreateClient {
            details: ClientDetails {
                name: "First".into(),
                industry: Some("Fintech".into()),
                website: Some("https://first.example".into()),
                fee_basis_points: 2000,
                status: ClientStatus::Active,
                owner: Some(OWNER.into()),
                notes: String::new(),
                contacts: vec![ContactDetails {
                    id: Some(CONTACT_ID_FIRST),
                    name: "Fiona Hiring".into(),
                    title: Some("Head of Talent".into()),
                    email: Some("fiona@first.example".into()),
                    phone: None,
                }],
            },
        },
        seed_time(0),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn second_client() -> Client {
    Client::create(
        CLIENT_ID_SECOND,
        CreateClient {
            details: ClientDetails {
                name: "Second".into(),
                fee_basis_points: 1500,
                ..Default::default()
            },
        },
        seed_time(1),
    )
    .expect("seed data satisfies the domain's invariants")
    .0
}

pub fn clients() -> Vec<Client> {
    vec![first_client(), second_client()]
}

/// Saves only what's missing, so a deployed environment can re-run it on every
/// release without failing or undoing edits to seeded entities. Announces each
/// client it saves, as of when it was created, so a copy kept from the topic
/// has it too.
pub async fn standard(pool: &PgPool) -> AppResult<()> {
    let repo = PgClientRepository::new(pool.clone());
    let mut tx = PgTransactions::new(pool.clone()).begin().await?;
    for client in clients() {
        if repo.get(client.id()).await?.is_none() {
            let version = repo.save(&mut tx, &client, Expected::New).await?;
            PgEventPublisher::new(Arc::new(FixedClock::new(client.created_at())))
                .publish(&mut tx, pending(&client, version, ClientEvent::Created))
                .await?;
        }
    }
    tx.commit().await
}
