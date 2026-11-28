use super::{PendingEvent, Version};
use crate::domain::{Interview, InterviewEvent};
use interviews_api::events::v1::{self, InterviewTopic};

/// Where the domain's events meet the published contract.
pub(crate) fn pending(
    interview: &Interview,
    version: Version,
    event: InterviewEvent,
) -> PendingEvent {
    let event = match event {
        InterviewEvent::Scheduled => v1::InterviewEvent::Scheduled,
        InterviewEvent::Rescheduled => v1::InterviewEvent::Rescheduled,
        InterviewEvent::Cancelled => v1::InterviewEvent::Cancelled,
        InterviewEvent::OutcomeRecorded => v1::InterviewEvent::OutcomeRecorded,
    };
    PendingEvent::on::<InterviewTopic>(version, &state(interview), event)
}

/// Feedback stays private to this module.
pub(crate) fn state(interview: &Interview) -> v1::Interview {
    let slot = interview.slot();
    v1::Interview {
        id: interview.id().as_uuid(),
        application_id: interview.application_id(),
        kind: slot.kind.as_str().into(),
        scheduled_at: slot.scheduled_at,
        duration_minutes: slot.duration_minutes,
        interviewers: slot.interviewers.clone(),
        status: interview.status().as_str().into(),
        outcome: interview.outcome().map(|o| o.as_str().into()),
    }
}
