use super::{Expected, ListQuery, Listed, Tx, Version, Versioned};
use crate::domain::{Placement, PlacementId, PlacementStatus};
use app_authz::Rows;
use app_error::AppResult;
use chrono::NaiveDate;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementSortKey {
    PlacedOn,
    Salary,
    Fee,
    CandidateName,
    ClientName,
}

/// What a list narrows placements to; each `None` doesn't narrow.
#[derive(Debug, Clone, Default)]
pub struct PlacementFilter {
    pub client_id: Option<Uuid>,
    pub status: Option<PlacementStatus>,
    /// Placed on or after.
    pub from: Option<NaiveDate>,
    /// Placed on or before.
    pub to: Option<NaiveDate>,
}

/// A placement as it is shown: with the names the copies of candidates, jobs
/// and clients know, `None` while one is unknown to them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementListing {
    pub placement: Versioned<Placement>,
    pub candidate_name: Option<String>,
    pub job_title: Option<String>,
    pub client_name: Option<String>,
}

/// Reads run on the pool; writes run in the caller's unit of work.
#[async_trait::async_trait]
pub trait PlacementRepository: Send + Sync {
    async fn get(&self, id: PlacementId) -> AppResult<Option<Versioned<Placement>>>;
    /// The placement made from the application, if any.
    async fn of_application(&self, application_id: Uuid) -> AppResult<Option<PlacementId>>;
    /// With the names from the copies; `unavailable` until they have caught up.
    async fn listing(&self, placement: Versioned<Placement>) -> AppResult<PlacementListing>;
    /// Most-recently placed first unless sorted otherwise. Only the rows the
    /// caller may see, counted in the total too; `unavailable` until the copies
    /// have caught up.
    async fn list(
        &self,
        query: &ListQuery<PlacementSortKey>,
        filter: &PlacementFilter,
        rows: &Rows,
    ) -> AppResult<Listed<PlacementListing>>;
    /// [`Expected::Version`] updates only if the stored version matches, else
    /// `PreconditionFailed`. Returns the new version.
    async fn save(
        &self,
        tx: &mut Tx,
        placement: &Placement,
        expected: Expected,
    ) -> AppResult<Version>;
}

/// The job's client and that client's agreed fee rate, as the copies of jobs
/// and clients know them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobTerms {
    pub client_id: Uuid,
    /// `None` while the client is unknown to the copy of clients.
    pub fee_basis_points: Option<u32>,
}

#[async_trait::async_trait]
pub trait PlacementSources: Send + Sync {
    /// `None` while the job is unknown to the copy of jobs.
    async fn job_terms(&self, tx: &mut Tx, job_id: Uuid) -> AppResult<Option<JobTerms>>;
}

/// Revenue earned by placements not fallen through, in a period.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RevenueReport {
    pub placements: i64,
    pub revenue: i64,
    /// Oldest first.
    pub by_month: Vec<MonthRevenue>,
    /// Highest revenue first.
    pub by_client: Vec<ClientRevenue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthRevenue {
    /// The month's first day.
    pub month: NaiveDate,
    pub placements: i64,
    pub revenue: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientRevenue {
    pub client_id: Uuid,
    pub client_name: Option<String>,
    pub placements: i64,
    pub revenue: i64,
}

#[async_trait::async_trait]
pub trait RevenueReports: Send + Sync {
    /// Placed between `from` and `to`, both inclusive when given.
    async fn revenue(
        &self,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
    ) -> AppResult<RevenueReport>;
}
