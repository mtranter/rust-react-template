//! Ids, timestamps, and the version are plain strings so the generated TS client
//! stays dependency-free.

use crate::application::{ApplicationListing, ApplicationSortKey};
use crate::domain::Stage;
use app_persistence::{Direction, Sort};
use app_web::SortParam;
use poem_openapi::{Enum, Object};

#[derive(Debug, Clone, Copy, Enum, Default)]
#[oai(rename_all = "lowercase")]
pub enum StageDto {
    #[default]
    Sourced,
    Screened,
    Submitted,
    Interviewing,
    Offer,
    Placed,
    Rejected,
}

impl From<StageDto> for Stage {
    fn from(s: StageDto) -> Self {
        match s {
            StageDto::Sourced => Self::Sourced,
            StageDto::Screened => Self::Screened,
            StageDto::Submitted => Self::Submitted,
            StageDto::Interviewing => Self::Interviewing,
            StageDto::Offer => Self::Offer,
            StageDto::Placed => Self::Placed,
            StageDto::Rejected => Self::Rejected,
        }
    }
}

impl From<Stage> for StageDto {
    fn from(s: Stage) -> Self {
        match s {
            Stage::Sourced => Self::Sourced,
            Stage::Screened => Self::Screened,
            Stage::Submitted => Self::Submitted,
            Stage::Interviewing => Self::Interviewing,
            Stage::Offer => Self::Offer,
            Stage::Placed => Self::Placed,
            Stage::Rejected => Self::Rejected,
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CreateApplicationRequest {
    /// The candidate's id (from `list_candidates`).
    pub candidate_id: String,
    /// The job's id (from `list_jobs`).
    pub job_id: String,
    /// Defaults to `sourced`.
    #[oai(default)]
    pub stage: StageDto,
    /// The offered yearly salary in whole currency units; required at `offer`
    /// or `placed`.
    pub salary: Option<i64>,
}

/// Carries no version: it travels only in the `If-Match` header.
#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct MoveApplicationRequest {
    pub stage: StageDto,
    /// The offered yearly salary in whole currency units: required to move to
    /// `offer` unless one was already given; replaces it when sent.
    pub salary: Option<i64>,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ApplicationResponse {
    pub id: String,
    pub candidate_id: String,
    /// Absent while the candidate hasn't reached this module yet.
    pub candidate_name: Option<String>,
    pub job_id: String,
    /// Absent while the job hasn't reached this module yet.
    pub job_title: Option<String>,
    pub stage: StageDto,
    pub salary: Option<i64>,
    pub created_at: String,
    pub stage_changed_at: String,
    /// Optimistic-concurrency version. Echo it back in `If-Match` to move this
    /// application; a stale value is refused with `412 Precondition Failed`.
    /// Also mirrored in the `ETag` response header for single-item reads.
    pub version: String,
}

impl From<ApplicationListing> for ApplicationResponse {
    fn from(listing: ApplicationListing) -> Self {
        let ApplicationListing {
            application,
            candidate_name,
            job_title,
        } = listing;
        let a = application.entity;
        Self {
            id: a.id().to_string(),
            candidate_id: a.candidate_id().to_string(),
            candidate_name,
            job_id: a.job_id().to_string(),
            job_title,
            stage: a.stage().into(),
            salary: a.salary(),
            created_at: a.created_at().to_rfc3339(),
            stage_changed_at: a.stage_changed_at().to_rfc3339(),
            version: application.version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Enum)]
pub enum ApplicationSort {
    #[oai(rename = "candidateName")]
    CandidateNameAsc,
    #[oai(rename = "-candidateName")]
    CandidateNameDesc,
    #[oai(rename = "jobTitle")]
    JobTitleAsc,
    #[oai(rename = "-jobTitle")]
    JobTitleDesc,
    #[oai(rename = "stage")]
    StageAsc,
    #[oai(rename = "-stage")]
    StageDesc,
    #[oai(rename = "stageChangedAt")]
    StageChangedAtAsc,
    #[oai(rename = "-stageChangedAt")]
    StageChangedAtDesc,
    #[oai(rename = "createdAt")]
    CreatedAtAsc,
    #[oai(rename = "-createdAt")]
    CreatedAtDesc,
}

impl SortParam for ApplicationSort {
    type Key = ApplicationSortKey;

    fn sort(self) -> Sort<ApplicationSortKey> {
        use ApplicationSortKey as K;
        let (key, direction) = match self {
            Self::CandidateNameAsc => (K::CandidateName, Direction::Asc),
            Self::CandidateNameDesc => (K::CandidateName, Direction::Desc),
            Self::JobTitleAsc => (K::JobTitle, Direction::Asc),
            Self::JobTitleDesc => (K::JobTitle, Direction::Desc),
            Self::StageAsc => (K::Stage, Direction::Asc),
            Self::StageDesc => (K::Stage, Direction::Desc),
            Self::StageChangedAtAsc => (K::StageChangedAt, Direction::Asc),
            Self::StageChangedAtDesc => (K::StageChangedAt, Direction::Desc),
            Self::CreatedAtAsc => (K::CreatedAt, Direction::Asc),
            Self::CreatedAtDesc => (K::CreatedAt, Direction::Desc),
        };
        Sort { key, direction }
    }
}
