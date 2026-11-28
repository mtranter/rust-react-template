//! Ids, dates, and the version are plain strings so the generated TS client
//! stays dependency-free.

use crate::application::{PlacementListing, PlacementSortKey, RevenueReport};
use crate::domain::{PlacementFollowUp, PlacementStatus};
use app_error::AppError;
use app_persistence::{Direction, Sort};
use app_web::{ApiResult, SortParam};
use chrono::NaiveDate;
use poem_openapi::{Enum, Object};

#[derive(Debug, Clone, Copy, Enum, Default)]
#[oai(rename_all = "snake_case")]
pub enum PlacementStatusDto {
    #[default]
    Placed,
    Started,
    FellThrough,
}

impl From<PlacementStatusDto> for PlacementStatus {
    fn from(s: PlacementStatusDto) -> Self {
        match s {
            PlacementStatusDto::Placed => Self::Placed,
            PlacementStatusDto::Started => Self::Started,
            PlacementStatusDto::FellThrough => Self::FellThrough,
        }
    }
}

impl From<PlacementStatus> for PlacementStatusDto {
    fn from(s: PlacementStatus) -> Self {
        match s {
            PlacementStatus::Placed => Self::Placed,
            PlacementStatus::Started => Self::Started,
            PlacementStatus::FellThrough => Self::FellThrough,
        }
    }
}

pub fn date(raw: &str, path: &str) -> ApiResult<NaiveDate> {
    raw.parse()
        .map_err(|_| AppError::invalid_field(path, "must be a date, YYYY-MM-DD").into())
}

/// Carries no version: it travels only in the `If-Match` header.
#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct UpdatePlacementRequest {
    /// `YYYY-MM-DD`; required once `started`.
    pub start_date: Option<String>,
    /// Days from the start date during which a replacement is free.
    pub guarantee_days: u32,
    pub status: PlacementStatusDto,
}

impl UpdatePlacementRequest {
    pub fn into_follow_up(self) -> ApiResult<PlacementFollowUp> {
        Ok(PlacementFollowUp {
            start_date: self
                .start_date
                .filter(|s| !s.trim().is_empty())
                .map(|s| date(s.trim(), "startDate"))
                .transpose()?,
            guarantee_days: self.guarantee_days,
            status: self.status.into(),
        })
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct PlacementResponse {
    pub id: String,
    /// The pipeline application placed.
    pub application_id: String,
    pub candidate_id: String,
    /// From the copy of candidates; absent while it doesn't know the candidate.
    pub candidate_name: Option<String>,
    pub job_id: String,
    pub job_title: Option<String>,
    pub client_id: String,
    pub client_name: Option<String>,
    /// Yearly, in whole currency units.
    pub salary: i64,
    /// The client's agreed rate when placed, in basis points of salary.
    pub fee_basis_points: u32,
    /// `salary × feeBasisPoints / 10000`, rounded down.
    pub fee: i64,
    pub placed_on: String,
    pub start_date: Option<String>,
    pub guarantee_days: u32,
    pub guarantee_ends_on: Option<String>,
    pub status: PlacementStatusDto,
    pub created_at: String,
    /// Optimistic-concurrency version. Echo it back in `If-Match` to update this
    /// placement; a stale value is refused with `412 Precondition Failed`. Also
    /// mirrored in the `ETag` response header for single-item reads.
    pub version: String,
}

impl From<PlacementListing> for PlacementResponse {
    fn from(listing: PlacementListing) -> Self {
        let p = &listing.placement.entity;
        let terms = p.terms();
        let follow_up = p.follow_up();
        Self {
            id: p.id().to_string(),
            application_id: terms.application_id.to_string(),
            candidate_id: terms.candidate_id.to_string(),
            candidate_name: listing.candidate_name,
            job_id: terms.job_id.to_string(),
            job_title: listing.job_title,
            client_id: terms.client_id.to_string(),
            client_name: listing.client_name,
            salary: terms.salary,
            fee_basis_points: terms.fee_basis_points,
            fee: p.fee(),
            placed_on: terms.placed_on.to_string(),
            start_date: follow_up.start_date.map(|d| d.to_string()),
            guarantee_days: follow_up.guarantee_days,
            guarantee_ends_on: p.guarantee_ends_on().map(|d| d.to_string()),
            status: p.status().into(),
            created_at: p.created_at().to_rfc3339(),
            version: listing.placement.version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct MonthRevenueResponse {
    /// `YYYY-MM`.
    pub month: String,
    pub placements: i64,
    pub revenue: i64,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ClientRevenueResponse {
    pub client_id: String,
    pub client_name: Option<String>,
    pub placements: i64,
    pub revenue: i64,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct RevenueReportResponse {
    pub placements: i64,
    /// The sum of the placements' fees, in whole currency units.
    pub revenue: i64,
    pub by_month: Vec<MonthRevenueResponse>,
    pub by_client: Vec<ClientRevenueResponse>,
}

impl From<RevenueReport> for RevenueReportResponse {
    fn from(r: RevenueReport) -> Self {
        Self {
            placements: r.placements,
            revenue: r.revenue,
            by_month: r
                .by_month
                .into_iter()
                .map(|m| MonthRevenueResponse {
                    month: m.month.format("%Y-%m").to_string(),
                    placements: m.placements,
                    revenue: m.revenue,
                })
                .collect(),
            by_client: r
                .by_client
                .into_iter()
                .map(|c| ClientRevenueResponse {
                    client_id: c.client_id.to_string(),
                    client_name: c.client_name,
                    placements: c.placements,
                    revenue: c.revenue,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, Enum)]
pub enum PlacementSort {
    #[oai(rename = "placedOn")]
    PlacedOnAsc,
    #[oai(rename = "-placedOn")]
    PlacedOnDesc,
    #[oai(rename = "salary")]
    SalaryAsc,
    #[oai(rename = "-salary")]
    SalaryDesc,
    #[oai(rename = "fee")]
    FeeAsc,
    #[oai(rename = "-fee")]
    FeeDesc,
    #[oai(rename = "candidateName")]
    CandidateNameAsc,
    #[oai(rename = "-candidateName")]
    CandidateNameDesc,
    #[oai(rename = "clientName")]
    ClientNameAsc,
    #[oai(rename = "-clientName")]
    ClientNameDesc,
}

impl SortParam for PlacementSort {
    type Key = PlacementSortKey;

    fn sort(self) -> Sort<PlacementSortKey> {
        use Direction::{Asc, Desc};
        use PlacementSortKey as K;
        let (key, direction) = match self {
            Self::PlacedOnAsc => (K::PlacedOn, Asc),
            Self::PlacedOnDesc => (K::PlacedOn, Desc),
            Self::SalaryAsc => (K::Salary, Asc),
            Self::SalaryDesc => (K::Salary, Desc),
            Self::FeeAsc => (K::Fee, Asc),
            Self::FeeDesc => (K::Fee, Desc),
            Self::CandidateNameAsc => (K::CandidateName, Asc),
            Self::CandidateNameDesc => (K::CandidateName, Desc),
            Self::ClientNameAsc => (K::ClientName, Asc),
            Self::ClientNameDesc => (K::ClientName, Desc),
        };
        Sort { key, direction }
    }
}
