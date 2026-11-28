use super::{Expected, ListQuery, Listed, Tx, Version, Versioned};
use crate::domain::{Application, ApplicationId, Stage};
use app_authz::Rows;
use app_error::AppResult;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationSortKey {
    CandidateName,
    JobTitle,
    Stage,
    StageChangedAt,
    CreatedAt,
}

/// What a list narrows applications to; each `None` doesn't narrow.
#[derive(Debug, Clone, Default)]
pub struct ApplicationFilter {
    pub job_id: Option<Uuid>,
    pub candidate_id: Option<Uuid>,
    pub stage: Option<Stage>,
}

/// An application as the board shows it: with its candidate's name and job's
/// title from this module's copies, `None` while either is unknown to them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationListing {
    pub application: Versioned<Application>,
    pub candidate_name: Option<String>,
    pub job_title: Option<String>,
}

/// Reads run on the pool; writes run in the caller's unit of work.
#[async_trait::async_trait]
pub trait ApplicationRepository: Send + Sync {
    async fn get(&self, id: ApplicationId) -> AppResult<Option<Versioned<Application>>>;
    /// Most-recent first unless sorted otherwise. Only the rows the caller may
    /// see, counted in the total too; `unavailable` until the copies of
    /// candidates and jobs have caught up.
    async fn list(
        &self,
        query: &ListQuery<ApplicationSortKey>,
        filter: &ApplicationFilter,
        rows: &Rows,
    ) -> AppResult<Listed<ApplicationListing>>;
    /// The candidate's name and job's title as the copies know them.
    async fn names(
        &self,
        candidate_id: Uuid,
        job_id: Uuid,
    ) -> AppResult<(Option<String>, Option<String>)>;
    /// [`Expected::New`] refuses a second application of one candidate to one
    /// job with a conflict. [`Expected::Version`] updates only if the stored
    /// version matches, else `PreconditionFailed`. Returns the new version.
    async fn save(
        &self,
        tx: &mut Tx,
        application: &Application,
        expected: Expected,
    ) -> AppResult<Version>;
}
