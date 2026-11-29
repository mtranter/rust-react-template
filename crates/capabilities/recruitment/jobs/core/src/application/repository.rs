use super::{Expected, ListQuery, Listed, Tx, Version, Versioned};
use crate::domain::{Job, JobId, JobStatus};
use app_authz::Rows;
use app_error::AppResult;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobSortKey {
    Title,
    ClientName,
    Status,
    CreatedAt,
}

/// What a list narrows jobs to; each `None` doesn't narrow.
#[derive(Debug, Clone, Default)]
pub struct JobFilter {
    pub client_id: Option<Uuid>,
    pub status: Option<JobStatus>,
    /// Jobs requiring this skill, ignoring case.
    pub skill: Option<String>,
}

/// A job as a list shows it: with its client's name from the copy of clients,
/// `None` while that client is unknown to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobListing {
    pub job: Versioned<Job>,
    pub client_name: Option<String>,
}

/// Reads run on the pool; writes run in the caller's unit of work.
#[async_trait::async_trait]
pub trait JobRepository: Send + Sync {
    async fn get(&self, id: JobId) -> AppResult<Option<Versioned<Job>>>;
    /// Most-recent first unless sorted otherwise. Only the rows the caller may
    /// see, counted in the total too; `unavailable` until the copy of clients
    /// has caught up.
    async fn list(
        &self,
        query: &ListQuery<JobSortKey>,
        filter: &JobFilter,
        rows: &Rows,
    ) -> AppResult<Listed<JobListing>>;
    /// The client's name as the copy of clients knows it.
    async fn client_name(&self, client_id: Uuid) -> AppResult<Option<String>>;
    /// The titles of those of `ids` that exist.
    async fn titles(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>>;
    /// [`Expected::Version`] updates only if the stored version matches, else
    /// `PreconditionFailed`. Returns the new version.
    async fn save(&self, tx: &mut Tx, job: &Job, expected: Expected) -> AppResult<Version>;
}
