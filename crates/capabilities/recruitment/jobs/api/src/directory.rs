use app_error::AppResult;
use async_trait::async_trait;
use std::collections::HashMap;
use uuid::Uuid;

/// What other modules may ask of `jobs` to decide or to show (ADR 0009).
#[async_trait]
pub trait JobDirectory: Send + Sync {
    /// The client the job is for; `None` when there is no such job.
    async fn client_of(&self, id: Uuid) -> AppResult<Option<Uuid>>;
    /// The titles of those of `ids` that exist; the others are left out.
    async fn titles(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>>;
}
