use super::{Expected, ListQuery, Listed, Tx, Version, Versioned};
use crate::domain::{Interview, InterviewId, InterviewStatus};
use app_authz::Rows;
use app_error::AppResult;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterviewSortKey {
    ScheduledAt,
    CandidateName,
    JobTitle,
    Status,
    CreatedAt,
}

/// What a list narrows interviews to; each `None` doesn't narrow.
#[derive(Debug, Clone, Default)]
pub struct InterviewFilter {
    pub application_id: Option<Uuid>,
    pub candidate_id: Option<Uuid>,
    pub job_id: Option<Uuid>,
    pub status: Option<InterviewStatus>,
    /// Scheduled at or after.
    pub from: Option<DateTime<Utc>>,
    /// Scheduled before.
    pub to: Option<DateTime<Utc>>,
}

/// An application as the copy of pipeline's knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationRef {
    pub candidate_id: Uuid,
    pub job_id: Uuid,
    pub stage: String,
    pub candidate_name: Option<String>,
    pub job_title: Option<String>,
}

/// An interview as a list shows it: with its application's candidate and job,
/// each `None` while the copies don't know it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterviewListing {
    pub interview: Versioned<Interview>,
    pub candidate_id: Option<Uuid>,
    pub job_id: Option<Uuid>,
    pub candidate_name: Option<String>,
    pub job_title: Option<String>,
}

/// Reads run on the pool; writes run in the caller's unit of work.
#[async_trait::async_trait]
pub trait InterviewRepository: Send + Sync {
    async fn get(&self, id: InterviewId) -> AppResult<Option<Versioned<Interview>>>;
    /// Soonest first unless sorted otherwise. Only the rows the caller may
    /// see, counted in the total too; `unavailable` until the copies have caught up.
    async fn list(
        &self,
        query: &ListQuery<InterviewSortKey>,
        filter: &InterviewFilter,
        rows: &Rows,
    ) -> AppResult<Listed<InterviewListing>>;
    /// `unavailable` until the copies have caught up.
    async fn application(&self, id: Uuid) -> AppResult<Option<ApplicationRef>>;
    /// [`Expected::Version`] updates only if the stored version matches, else
    /// `PreconditionFailed`. Returns the new version.
    async fn save(
        &self,
        tx: &mut Tx,
        interview: &Interview,
        expected: Expected,
    ) -> AppResult<Version>;
}
