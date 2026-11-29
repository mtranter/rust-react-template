use app_error::AppResult;
use async_trait::async_trait;
use uuid::Uuid;

/// An application as other modules may decide on it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ApplicationRef {
    pub candidate_id: Uuid,
    pub job_id: Uuid,
    /// As `events::v1::Application::stage` names it.
    pub stage: String,
}

impl ApplicationRef {
    pub fn new(candidate_id: Uuid, job_id: Uuid, stage: impl Into<String>) -> Self {
        Self {
            candidate_id,
            job_id,
            stage: stage.into(),
        }
    }
}

/// What other modules may ask of `pipeline` to decide (ADR 0009).
#[async_trait]
pub trait ApplicationDirectory: Send + Sync {
    /// `None` when there is no such application.
    async fn application(&self, id: Uuid) -> AppResult<Option<ApplicationRef>>;
}
