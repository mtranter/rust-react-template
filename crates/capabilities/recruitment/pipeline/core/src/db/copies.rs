use crate::application::Tx;
use app_db::{Project, conn};
use app_error::{AppError, AppResult};
use app_events::TopicEnvelope;
use async_trait::async_trait;
use candidates_api::events::v1::{CandidateEvent, CandidateTopic};
use jobs_api::events::v1::{JobEvent, JobTopic};
use uuid::Uuid;

/// The queues feeding the first generation of each copy: renaming one strands
/// its copy, so a new shape is a new generation (a `_v2` queue and table).
pub const COPY_CANDIDATES: &str = "pipeline.copy_candidates";
pub const COPY_JOBS: &str = "pipeline.copy_jobs";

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
            INSERT INTO pipeline.candidate (id, name) VALUES ($1, $2)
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
        sqlx::query!("DELETE FROM pipeline.candidate WHERE id = $1", id)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}

pub struct JobRows;

#[async_trait]
impl Project<JobTopic> for JobRows {
    fn removes(&self, event: &JobEvent) -> bool {
        match event {
            JobEvent::Opened | JobEvent::Updated => false,
        }
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<JobTopic>) -> AppResult<()> {
        sqlx::query!(
            r#"
            INSERT INTO pipeline.job (id, client_id, title, status) VALUES ($1, $2, $3, $4)
            ON CONFLICT (id) DO UPDATE
            SET client_id = EXCLUDED.client_id, title = EXCLUDED.title, status = EXCLUDED.status
            "#,
            event.entity.id,
            event.entity.client_id,
            event.entity.title,
            event.entity.status,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, key: &str) -> AppResult<()> {
        let id: Uuid = key.parse().map_err(AppError::internal)?;
        sqlx::query!("DELETE FROM pipeline.job WHERE id = $1", id)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}
