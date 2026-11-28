use super::{Expected, ListQuery, Listed, Tx, Version, Versioned};
use crate::domain::{Application, ApplicationId};
use app_authz::Rows;
use app_error::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationSortKey {
    Name,
    CreatedAt,
}

/// Reads run on the pool; writes run in the caller's unit of work.
#[async_trait::async_trait]
pub trait ApplicationRepository: Send + Sync {
    async fn get(&self, id: ApplicationId) -> AppResult<Option<Versioned<Application>>>;
    /// Most-recent first unless sorted otherwise.
    /// Only the rows the caller may see, counted in the total too.
    async fn list(
        &self,
        query: &ListQuery<ApplicationSortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<Versioned<Application>>>;
    /// [`Expected::Version`] updates only if the stored version matches, else
    /// `PreconditionFailed`. Returns the new version.
    async fn save(
        &self,
        tx: &mut Tx,
        application: &Application,
        expected: Expected,
    ) -> AppResult<Version>;
}
