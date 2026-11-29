use super::{Expected, ListQuery, Listed, Tx, Version, Versioned};
use crate::domain::{Candidate, CandidateId, CandidateStatus, RemotePreference, Seniority};
use app_authz::Rows;
use app_error::AppResult;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateSortKey {
    Name,
    CreatedAt,
    SalaryExpectation,
}

/// Narrows a list: every given field must match.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandidateFilter {
    pub status: Option<CandidateStatus>,
    pub seniority: Option<Seniority>,
    pub remote_preference: Option<RemotePreference>,
    /// Has this skill, ignoring case.
    pub skill: Option<String>,
    /// Found in the name, email or location, ignoring case.
    pub text: Option<String>,
}

/// Reads run on the pool; writes run in the caller's unit of work.
#[async_trait::async_trait]
pub trait CandidateRepository: Send + Sync {
    async fn get(&self, id: CandidateId) -> AppResult<Option<Versioned<Candidate>>>;
    /// The names of those of `ids` that exist.
    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>>;
    /// Most-recent first unless sorted otherwise.
    /// Only the rows the caller may see, counted in the total too.
    async fn list(
        &self,
        query: &ListQuery<CandidateSortKey>,
        filter: &CandidateFilter,
        rows: &Rows,
    ) -> AppResult<Listed<Versioned<Candidate>>>;
    /// [`Expected::Version`] updates only if the stored version matches, else
    /// `PreconditionFailed`. Returns the new version.
    async fn save(
        &self,
        tx: &mut Tx,
        candidate: &Candidate,
        expected: Expected,
    ) -> AppResult<Version>;
}
