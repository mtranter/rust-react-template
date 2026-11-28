use crate::application::Tx;
use app_db::{Project, conn};
use app_error::{AppError, AppResult};
use app_events::TopicEnvelope;
use async_trait::async_trait;
use clients_api::events::v1::{ClientEvent, ClientTopic};
use uuid::Uuid;

/// The queue feeding the first generation of the copy of clients: renaming it
/// strands the copy, so a new shape is a new generation (a `_v2` queue and table).
pub const COPY_CLIENTS: &str = "jobs.copy_clients";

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
            INSERT INTO jobs.client (id, name) VALUES ($1, $2)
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

    async fn remove(&self, tx: &mut Tx, key: &str) -> AppResult<()> {
        let id: Uuid = key.parse().map_err(AppError::internal)?;
        sqlx::query!("DELETE FROM jobs.client WHERE id = $1", id)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}
