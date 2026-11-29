use crate::application::Tx;
use app_db::{Project, conn};
use app_error::{AppError, AppResult};
use app_events::TopicEnvelope;
use async_trait::async_trait;
use candidates_api::events::v1::{CandidateEvent, CandidateTopic};
use clients_api::events::v1::{ClientEvent, ClientTopic};
use uuid::Uuid;

/// The queues feeding the first generation of each copy: renaming one strands
/// its copy, so a new shape is a new generation (a `_v2` queue and table).
pub const COPY_CANDIDATES: &str = "placements.copy_candidates";
pub const COPY_CLIENTS: &str = "placements.copy_clients";
pub const COPIES: &[&str] = &[COPY_CANDIDATES, COPY_CLIENTS];

fn key(key: &str) -> AppResult<Uuid> {
    key.parse().map_err(AppError::internal)
}

pub struct CandidateRows;

#[async_trait]
impl Project<CandidateTopic> for CandidateRows {
    fn removes(&self, event: &CandidateEvent) -> bool {
        match event {
            CandidateEvent::Registered | CandidateEvent::Updated => false,
        }
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<CandidateTopic>) -> AppResult<()> {
        sqlx::query!(
            r#"
            INSERT INTO placements.candidate (id, name) VALUES ($1, $2)
            ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name
            "#,
            event.entity.id,
            event.entity.name,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, id: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM placements.candidate WHERE id = $1", key(id)?)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}

pub struct ClientRows;

#[async_trait]
impl Project<ClientTopic> for ClientRows {
    fn removes(&self, event: &ClientEvent) -> bool {
        match event {
            ClientEvent::Created | ClientEvent::Updated => false,
        }
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<ClientTopic>) -> AppResult<()> {
        sqlx::query!(
            r#"
            INSERT INTO placements.client (id, name) VALUES ($1, $2)
            ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name
            "#,
            event.entity.id,
            event.entity.name,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, id: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM placements.client WHERE id = $1", key(id)?)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}
