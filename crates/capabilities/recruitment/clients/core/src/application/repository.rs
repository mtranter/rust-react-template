use super::{Expected, ListQuery, Listed, Tx, Version, Versioned};
use crate::domain::{Client, ClientId};
use app_authz::Rows;
use app_error::AppResult;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientSortKey {
    Name,
    CreatedAt,
    Fee,
}

/// Reads run on the pool; writes run in the caller's unit of work.
#[async_trait::async_trait]
pub trait ClientRepository: Send + Sync {
    async fn get(&self, id: ClientId) -> AppResult<Option<Versioned<Client>>>;
    /// The names of those of `ids` that exist.
    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>>;
    /// Most-recent first unless sorted otherwise.
    /// Only the rows the caller may see, counted in the total too.
    async fn list(
        &self,
        query: &ListQuery<ClientSortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<Versioned<Client>>>;
    /// [`Expected::Version`] updates only if the stored version matches, else
    /// `PreconditionFailed`. Returns the new version.
    async fn save(&self, tx: &mut Tx, client: &Client, expected: Expected) -> AppResult<Version>;
}
