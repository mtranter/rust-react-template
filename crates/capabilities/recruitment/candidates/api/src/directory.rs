use app_error::AppResult;
use async_trait::async_trait;
use std::collections::HashMap;
use uuid::Uuid;

/// What other modules may ask of `candidates` to decide or to show (ADR 0009).
#[async_trait]
pub trait CandidateDirectory: Send + Sync {
    async fn exists(&self, id: Uuid) -> AppResult<bool>;
    /// The names of those of `ids` that exist; the others are left out.
    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>>;
}
