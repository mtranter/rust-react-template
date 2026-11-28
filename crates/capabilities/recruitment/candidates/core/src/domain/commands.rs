use super::{CandidateId, CandidateStatus, RemotePreference, Seniority};

/// Everything a recruiter keeps about a candidate, as entered: the aggregate
/// trims, bounds and normalises it.
#[derive(Debug, Clone)]
pub struct CandidateProfile {
    pub name: String,
    pub email: Option<String>,
    pub skills: Vec<String>,
    pub seniority: Seniority,
    pub location: String,
    pub remote_preference: RemotePreference,
    pub salary_expectation: Option<i64>,
    pub status: CandidateStatus,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct RegisterCandidate {
    pub profile: CandidateProfile,
}

#[derive(Debug, Clone)]
pub struct UpdateCandidate {
    pub candidate_id: CandidateId,
    pub profile: CandidateProfile,
}
