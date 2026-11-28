use crate::application::{JobTerms, PlacementSources, Tx};
use app_db::{Project, conn};
use app_error::{AppError, AppResult};
use app_events::TopicEnvelope;
use async_trait::async_trait;
use candidates_api::events::v1::{CandidateEvent, CandidateTopic};
use clients_api::events::v1::{ClientEvent, ClientTopic};
use jobs_api::events::v1::{JobEvent, JobTopic};
use uuid::Uuid;

/// The queues feeding the first generation of each copy: renaming one strands
/// its copy, so a new shape is a new generation (a `_v2` queue and table).
pub const COPY_CANDIDATES: &str = "placements.copy_candidates";
pub const COPY_JOBS: &str = "placements.copy_jobs";
pub const COPY_CLIENTS: &str = "placements.copy_clients";
pub const COPIES: &[&str] = &[COPY_CANDIDATES, COPY_JOBS, COPY_CLIENTS];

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
            INSERT INTO placements.job (id, client_id, title) VALUES ($1, $2, $3)
            ON CONFLICT (id) DO UPDATE SET client_id = EXCLUDED.client_id, title = EXCLUDED.title
            "#,
            event.entity.id,
            event.entity.client_id,
            event.entity.title,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, id: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM placements.job WHERE id = $1", key(id)?)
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
        let fee_basis_points =
            i32::try_from(event.entity.fee_basis_points).map_err(AppError::internal)?;
        sqlx::query!(
            r#"
            INSERT INTO placements.client (id, name, fee_basis_points) VALUES ($1, $2, $3)
            ON CONFLICT (id) DO UPDATE
            SET name = EXCLUDED.name, fee_basis_points = EXCLUDED.fee_basis_points
            "#,
            event.entity.id,
            event.entity.name,
            fee_basis_points,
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

/// Reads the copies in the reaction's own transaction.
pub struct PgPlacementSources;

#[async_trait]
impl PlacementSources for PgPlacementSources {
    async fn job_terms(&self, tx: &mut Tx, job_id: Uuid) -> AppResult<Option<JobTerms>> {
        let found = sqlx::query!(
            r#"
            SELECT j.client_id, c.fee_basis_points AS "fee_basis_points?"
            FROM placements.job j LEFT JOIN placements.client c ON c.id = j.client_id
            WHERE j.id = $1
            "#,
            job_id,
        )
        .fetch_optional(conn(tx))
        .await
        .map_err(AppError::internal)?;
        found
            .map(|r| {
                Ok(JobTerms {
                    client_id: r.client_id,
                    fee_basis_points: r
                        .fee_basis_points
                        .map(u32::try_from)
                        .transpose()
                        .map_err(AppError::internal)?,
                })
            })
            .transpose()
    }
}
