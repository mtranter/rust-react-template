//! Ids, timestamps, and the version are plain strings so the generated TS client
//! stays dependency-free.

use crate::application::{JobListing, JobSortKey};
use crate::domain::{JobDetails, JobStatus, Workplace};
use app_error::AppError;
use app_persistence::{Direction, Sort};
use app_web::{ApiResult, SortParam};
use poem_openapi::{Enum, Object};

#[derive(Debug, Clone, Copy, Enum, Default)]
#[oai(rename_all = "snake_case")]
pub enum JobStatusDto {
    #[default]
    Open,
    OnHold,
    Filled,
    Closed,
}

impl From<JobStatusDto> for JobStatus {
    fn from(s: JobStatusDto) -> Self {
        match s {
            JobStatusDto::Open => Self::Open,
            JobStatusDto::OnHold => Self::OnHold,
            JobStatusDto::Filled => Self::Filled,
            JobStatusDto::Closed => Self::Closed,
        }
    }
}

impl From<JobStatus> for JobStatusDto {
    fn from(s: JobStatus) -> Self {
        match s {
            JobStatus::Open => Self::Open,
            JobStatus::OnHold => Self::OnHold,
            JobStatus::Filled => Self::Filled,
            JobStatus::Closed => Self::Closed,
        }
    }
}

#[derive(Debug, Clone, Copy, Enum, Default)]
#[oai(rename_all = "camelCase")]
pub enum WorkplaceDto {
    #[default]
    Onsite,
    Hybrid,
    Remote,
}

impl From<WorkplaceDto> for Workplace {
    fn from(w: WorkplaceDto) -> Self {
        match w {
            WorkplaceDto::Onsite => Self::Onsite,
            WorkplaceDto::Hybrid => Self::Hybrid,
            WorkplaceDto::Remote => Self::Remote,
        }
    }
}

impl From<Workplace> for WorkplaceDto {
    fn from(w: Workplace) -> Self {
        match w {
            Workplace::Onsite => Self::Onsite,
            Workplace::Hybrid => Self::Hybrid,
            Workplace::Remote => Self::Remote,
        }
    }
}

/// A job's details, whole: an update replaces every field, the status included.
#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct JobRequest {
    /// The hiring client's id (from `list_clients`).
    pub client_id: String,
    pub title: String,
    #[oai(default)]
    pub description: String,
    /// Skills or technologies the role needs, e.g. "Rust", "Postgres".
    #[oai(default)]
    pub required_skills: Vec<String>,
    /// Bottom of the yearly salary band, in whole currency units.
    pub salary_min: Option<i64>,
    /// Top of the yearly salary band, in whole currency units.
    pub salary_max: Option<i64>,
    #[oai(default)]
    pub location: String,
    /// Defaults to `onsite`.
    #[oai(default)]
    pub workplace: WorkplaceDto,
    /// Defaults to `open`.
    #[oai(default)]
    pub status: JobStatusDto,
}

impl JobRequest {
    pub fn into_details(self) -> ApiResult<JobDetails> {
        let client_id = self
            .client_id
            .parse()
            .map_err(|_| AppError::invalid_field("clientId", "invalid client id"))?;
        Ok(JobDetails {
            client_id,
            title: self.title,
            description: self.description,
            required_skills: self.required_skills,
            salary_min: self.salary_min,
            salary_max: self.salary_max,
            location: self.location,
            workplace: self.workplace.into(),
            status: self.status.into(),
        })
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct JobResponse {
    pub id: String,
    pub client_id: String,
    /// The client's name, absent while it hasn't reached this module yet.
    pub client_name: Option<String>,
    pub title: String,
    pub description: String,
    pub required_skills: Vec<String>,
    pub salary_min: Option<i64>,
    pub salary_max: Option<i64>,
    pub location: String,
    pub workplace: WorkplaceDto,
    pub status: JobStatusDto,
    pub created_at: String,
    /// Optimistic-concurrency version. Echo it back in `If-Match` to update this
    /// job; a stale value is refused with `412 Precondition Failed`. Also
    /// mirrored in the `ETag` response header for single-item reads.
    pub version: String,
}

impl From<JobListing> for JobResponse {
    fn from(listing: JobListing) -> Self {
        let JobListing { job, client_name } = listing;
        let j = job.entity;
        Self {
            id: j.id().to_string(),
            client_id: j.client_id().to_string(),
            client_name,
            title: j.title().to_string(),
            description: j.description().to_string(),
            required_skills: j.required_skills().to_vec(),
            salary_min: j.salary_min(),
            salary_max: j.salary_max(),
            location: j.location().to_string(),
            workplace: j.workplace().into(),
            status: j.status().into(),
            created_at: j.created_at().to_rfc3339(),
            version: job.version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Enum)]
pub enum JobSort {
    #[oai(rename = "title")]
    TitleAsc,
    #[oai(rename = "-title")]
    TitleDesc,
    #[oai(rename = "clientName")]
    ClientNameAsc,
    #[oai(rename = "-clientName")]
    ClientNameDesc,
    #[oai(rename = "status")]
    StatusAsc,
    #[oai(rename = "-status")]
    StatusDesc,
    #[oai(rename = "createdAt")]
    CreatedAtAsc,
    #[oai(rename = "-createdAt")]
    CreatedAtDesc,
}

impl SortParam for JobSort {
    type Key = JobSortKey;

    fn sort(self) -> Sort<JobSortKey> {
        let (key, direction) = match self {
            Self::TitleAsc => (JobSortKey::Title, Direction::Asc),
            Self::TitleDesc => (JobSortKey::Title, Direction::Desc),
            Self::ClientNameAsc => (JobSortKey::ClientName, Direction::Asc),
            Self::ClientNameDesc => (JobSortKey::ClientName, Direction::Desc),
            Self::StatusAsc => (JobSortKey::Status, Direction::Asc),
            Self::StatusDesc => (JobSortKey::Status, Direction::Desc),
            Self::CreatedAtAsc => (JobSortKey::CreatedAt, Direction::Asc),
            Self::CreatedAtDesc => (JobSortKey::CreatedAt, Direction::Desc),
        };
        Sort { key, direction }
    }
}
