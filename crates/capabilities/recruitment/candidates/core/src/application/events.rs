use super::{PendingEvent, Version};
use crate::domain::{Candidate, CandidateEvent};
use candidates_api::events::v1::{self, CandidateTopic};

/// Where the domain's events meet the published contract.
pub(crate) fn pending(
    candidate: &Candidate,
    version: Version,
    event: CandidateEvent,
) -> PendingEvent {
    let event = match event {
        CandidateEvent::Registered => v1::CandidateEvent::Registered,
        CandidateEvent::Updated => v1::CandidateEvent::Updated,
    };
    PendingEvent::on::<CandidateTopic>(version, &state(candidate), event)
}

pub(crate) fn state(candidate: &Candidate) -> v1::Candidate {
    v1::Candidate {
        id: candidate.id().as_uuid(),
        name: candidate.name().to_string(),
        email: candidate.email().map(str::to_string),
        skills: candidate.skills().to_vec(),
        seniority: candidate.seniority().as_str().to_string(),
        location: candidate.location().to_string(),
        remote_preference: candidate.remote_preference().as_str().to_string(),
        salary_expectation: candidate.salary_expectation(),
        status: candidate.status().as_str().to_string(),
    }
}
