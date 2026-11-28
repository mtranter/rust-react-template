use super::{
    CancelInterview, InterviewError, InterviewEvent, InterviewId, InterviewOutcome,
    InterviewStatus, RecordOutcome, RescheduleInterview, ScheduleInterview, Slot,
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

const MIN_DURATION: i32 = 5;
const MAX_DURATION: i32 = 8 * 60;
const MAX_INTERVIEWERS: usize = 20;
const MAX_INTERVIEWER_LEN: usize = 200;
const MAX_LOCATION_LEN: usize = 500;
const MAX_FEEDBACK_LEN: usize = 10_000;

/// An interview of an application's candidate, from scheduling to its outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interview {
    id: InterviewId,
    application_id: Uuid,
    slot: Slot,
    status: InterviewStatus,
    outcome: Option<InterviewOutcome>,
    feedback: String,
    created_at: DateTime<Utc>,
}

/// An interview's persisted state, for [`Interview::restore`].
#[derive(Debug, Clone)]
pub struct Stored {
    pub id: InterviewId,
    pub application_id: Uuid,
    pub slot: Slot,
    pub status: InterviewStatus,
    pub outcome: Option<InterviewOutcome>,
    pub feedback: String,
    pub created_at: DateTime<Utc>,
}

impl Interview {
    pub fn schedule(
        id: InterviewId,
        cmd: ScheduleInterview,
        now: DateTime<Utc>,
    ) -> Result<(Self, InterviewEvent), InterviewError> {
        if cmd.application_id.is_nil() {
            return Err(InterviewError::NoApplication);
        }
        let interview = Self {
            id,
            application_id: cmd.application_id,
            slot: validate(cmd.slot)?,
            status: InterviewStatus::Scheduled,
            outcome: None,
            feedback: String::new(),
            created_at: now,
        };
        Ok((interview, InterviewEvent::Scheduled))
    }

    /// Replaces the slot. On error the interview is left unchanged.
    pub fn reschedule(
        &mut self,
        cmd: RescheduleInterview,
    ) -> Result<InterviewEvent, InterviewError> {
        self.require_scheduled()?;
        self.slot = validate(cmd.slot)?;
        Ok(InterviewEvent::Rescheduled)
    }

    pub fn cancel(&mut self, _cmd: CancelInterview) -> Result<InterviewEvent, InterviewError> {
        self.require_scheduled()?;
        self.status = InterviewStatus::Cancelled;
        Ok(InterviewEvent::Cancelled)
    }

    /// Completes the interview; recording again corrects the outcome and feedback.
    pub fn record_outcome(&mut self, cmd: RecordOutcome) -> Result<InterviewEvent, InterviewError> {
        if self.status == InterviewStatus::Cancelled {
            return Err(InterviewError::Cancelled);
        }
        let feedback = cmd.feedback.trim();
        if feedback.chars().count() > MAX_FEEDBACK_LEN {
            return Err(InterviewError::FieldTooLong {
                field: "feedback",
                max: MAX_FEEDBACK_LEN,
            });
        }
        self.feedback = feedback.to_string();
        self.outcome = Some(cmd.outcome);
        self.status = InterviewStatus::Completed;
        Ok(InterviewEvent::OutcomeRecorded)
    }

    /// Skips invariants: for repositories rebuilding persisted state only.
    pub fn restore(s: Stored) -> Self {
        Self {
            id: s.id,
            application_id: s.application_id,
            slot: s.slot,
            status: s.status,
            outcome: s.outcome,
            feedback: s.feedback,
            created_at: s.created_at,
        }
    }

    fn require_scheduled(&self) -> Result<(), InterviewError> {
        match self.status {
            InterviewStatus::Scheduled => Ok(()),
            other => Err(InterviewError::NotScheduled(other)),
        }
    }

    pub fn id(&self) -> InterviewId {
        self.id
    }

    pub fn application_id(&self) -> Uuid {
        self.application_id
    }

    pub fn slot(&self) -> &Slot {
        &self.slot
    }

    pub fn status(&self) -> InterviewStatus {
        self.status
    }

    pub fn outcome(&self) -> Option<InterviewOutcome> {
        self.outcome
    }

    pub fn feedback(&self) -> &str {
        &self.feedback
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

fn validate(slot: Slot) -> Result<Slot, InterviewError> {
    if !(MIN_DURATION..=MAX_DURATION).contains(&slot.duration_minutes) {
        return Err(InterviewError::InvalidDuration {
            min: MIN_DURATION,
            max: MAX_DURATION,
        });
    }
    let interviewers: Vec<String> = slot
        .interviewers
        .iter()
        .map(|i| i.trim().to_string())
        .collect();
    if interviewers.len() > MAX_INTERVIEWERS
        || interviewers
            .iter()
            .any(|i| i.is_empty() || i.chars().count() > MAX_INTERVIEWER_LEN)
    {
        return Err(InterviewError::InvalidInterviewers {
            max: MAX_INTERVIEWERS,
            max_len: MAX_INTERVIEWER_LEN,
        });
    }
    let location = slot.location.trim().to_string();
    if location.chars().count() > MAX_LOCATION_LEN {
        return Err(InterviewError::FieldTooLong {
            field: "location",
            max: MAX_LOCATION_LEN,
        });
    }
    Ok(Slot {
        interviewers,
        location,
        ..slot
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::InterviewKind;

    fn slot() -> Slot {
        Slot {
            kind: InterviewKind::Video,
            scheduled_at: Utc::now(),
            duration_minutes: 45,
            interviewers: vec!["  Ada ".into()],
            location: " https://meet.example/x ".into(),
        }
    }

    fn scheduled() -> Interview {
        Interview::schedule(
            InterviewId::new(),
            ScheduleInterview {
                application_id: Uuid::new_v4(),
                slot: slot(),
            },
            Utc::now(),
        )
        .unwrap()
        .0
    }

    #[test]
    fn scheduling_trims_and_bounds_the_slot() {
        let i = scheduled();
        assert_eq!(i.slot().interviewers, ["Ada"]);
        assert_eq!(i.slot().location, "https://meet.example/x");
        assert_eq!(i.status(), InterviewStatus::Scheduled);
        let bad = Interview::schedule(
            InterviewId::new(),
            ScheduleInterview {
                application_id: Uuid::new_v4(),
                slot: Slot {
                    duration_minutes: 0,
                    ..slot()
                },
            },
            Utc::now(),
        );
        assert!(matches!(bad, Err(InterviewError::InvalidDuration { .. })));
    }

    #[test]
    fn a_cancelled_interview_can_neither_move_nor_have_an_outcome() {
        let mut i = scheduled();
        let id = i.id();
        assert_eq!(
            i.cancel(CancelInterview { interview_id: id }),
            Ok(InterviewEvent::Cancelled)
        );
        let before = i.clone();
        assert_eq!(
            i.reschedule(RescheduleInterview {
                interview_id: id,
                slot: slot()
            }),
            Err(InterviewError::NotScheduled(InterviewStatus::Cancelled))
        );
        assert_eq!(
            i.record_outcome(RecordOutcome {
                interview_id: id,
                outcome: InterviewOutcome::Passed,
                feedback: String::new()
            }),
            Err(InterviewError::Cancelled)
        );
        assert_eq!(i, before);
    }

    #[test]
    fn recording_an_outcome_completes_it_and_can_be_corrected() {
        let mut i = scheduled();
        let id = i.id();
        let record = |outcome| RecordOutcome {
            interview_id: id,
            outcome,
            feedback: " strong ".into(),
        };
        assert_eq!(
            i.record_outcome(record(InterviewOutcome::OnHold)),
            Ok(InterviewEvent::OutcomeRecorded)
        );
        assert_eq!(
            i.record_outcome(record(InterviewOutcome::Passed)),
            Ok(InterviewEvent::OutcomeRecorded)
        );
        assert_eq!(i.status(), InterviewStatus::Completed);
        assert_eq!(i.outcome(), Some(InterviewOutcome::Passed));
        assert_eq!(i.feedback(), "strong");
        assert!(i.cancel(CancelInterview { interview_id: id }).is_err());
    }
}
