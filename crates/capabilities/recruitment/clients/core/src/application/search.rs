use super::{Listed, PageRequest};
use app_error::AppResult;
use uuid::Uuid;

/// A read model from the module's search copy, not the aggregate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientMatch {
    pub id: Uuid,
    pub name: String,
}

#[async_trait::async_trait]
pub trait ClientSearch: Send + Sync {
    /// By name, case-insensitively by its start; `unavailable` until the copy
    /// has caught up.
    async fn search(&self, name: &str, page: PageRequest) -> AppResult<Listed<ClientMatch>>;
}
