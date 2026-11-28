use crate::application::Tx;
use app_db::{Project, conn};
use app_error::{AppError, AppResult};
use app_events::TopicEnvelope;
use async_trait::async_trait;
use candidates_api::events::v1::{CandidateEvent, CandidateTopic};
use jobs_api::events::v1::{JobEvent, JobTopic};
use pipeline_api::events::v1::{ApplicationEvent, ApplicationTopic};
use uuid::Uuid;

/// The queues feeding the first generation of the copies: renaming one strands
/// its copy, so a new shape is a new generation (a `_v2` queue and table).
pub const COPY_APPLICATIONS: &str = "interviews.copy_applications";
pub const COPY_CANDIDATES: &str = "interviews.copy_candidates";
pub const COPY_JOBS: &str = "interviews.copy_jobs";

fn key(key: &str) -> AppResult<Uuid> {
    key.parse().map_err(AppError::internal)
}

pub struct ApplicationRows;

#[async_trait]
impl Project<ApplicationTopic> for ApplicationRows {
    fn removes(&self, event: &ApplicationEvent) -> bool {
        match event {
            ApplicationEvent::Created | ApplicationEvent::StageChanged => false,
        }
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<ApplicationTopic>) -> AppResult<()> {
        let a = &event.entity;
        sqlx::query!(
            r#"
            INSERT INTO interviews.application (id, candidate_id, job_id, stage)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (id) DO UPDATE SET candidate_id = EXCLUDED.candidate_id,
                job_id = EXCLUDED.job_id, stage = EXCLUDED.stage
            "#,
            a.id,
            a.candidate_id,
            a.job_id,
            a.stage,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, k: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM interviews.application WHERE id = $1", key(k)?)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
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
            INSERT INTO interviews.candidate (id, name) VALUES ($1, $2)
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

    async fn remove(&self, tx: &mut Tx, k: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM interviews.candidate WHERE id = $1", key(k)?)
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
            INSERT INTO interviews.job (id, title) VALUES ($1, $2)
            ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title
            "#,
            event.entity.id,
            event.entity.title,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, k: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM interviews.job WHERE id = $1", key(k)?)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}
