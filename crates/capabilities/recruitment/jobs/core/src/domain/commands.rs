use super::{JobId, JobStatus, Workplace};
use uuid::Uuid;

/// A job's details as a caller states them, whole: an update replaces them all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobDetails {
    pub client_id: Uuid,
    pub title: String,
    pub description: String,
    pub required_skills: Vec<String>,
    pub salary_min: Option<i64>,
    pub salary_max: Option<i64>,
    pub location: String,
    pub workplace: Workplace,
    pub status: JobStatus,
}

#[derive(Debug, Clone)]
pub struct OpenJob {
    pub details: JobDetails,
}

#[derive(Debug, Clone)]
pub struct UpdateJob {
    pub job_id: JobId,
    pub details: JobDetails,
}
