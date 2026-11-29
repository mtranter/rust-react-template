use app_error::AppResult;
use async_trait::async_trait;
use std::collections::HashMap;
use uuid::Uuid;

/// What other modules may ask of `clients` to decide or to show (ADR 0009).
#[async_trait]
pub trait ClientDirectory: Send + Sync {
    /// The client's agreed fee rate, in basis points; `None` when there is no
    /// such client.
    async fn fee_basis_points(&self, id: Uuid) -> AppResult<Option<u32>>;
    /// The names of those of `ids` that exist; the others are left out.
    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>>;
}
