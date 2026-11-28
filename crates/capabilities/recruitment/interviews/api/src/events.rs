//! What `interviews` announces (ADR 0012): one topic per aggregate root, each event
//! carrying the root as it now is.

pub mod v1 {
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    /// An interview as it now is, its private feedback aside. Enums are
    /// lowercase strings: `kind` phone|video|onsite|technical|final, `status`
    /// scheduled|completed|cancelled, `outcome` passed|rejected|on_hold. Only
    /// gains fields, each `#[serde(default)]`.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Interview {
        pub id: Uuid,
        pub application_id: Uuid,
        pub kind: String,
        pub scheduled_at: DateTime<Utc>,
        pub duration_minutes: i32,
        pub interviewers: Vec<String>,
        pub status: String,
        pub outcome: Option<String>,
    }

    app_events::topic! {
        /// Everything that happens to an interview, keyed by its id.
        pub topic InterviewTopic("interviews.interview.v1") {
            source: "/interviews",
            retention: app_events::TimeDelta::days(7),
            entity: Interview,
            key: |interview| interview.id.to_string(),
            events: InterviewEvent, InterviewEventKind;
            InterviewScheduled => Scheduled: "interviews.interview_scheduled",
            InterviewRescheduled => Rescheduled: "interviews.interview_rescheduled",
            InterviewCancelled => Cancelled: "interviews.interview_cancelled",
            InterviewOutcomeRecorded => OutcomeRecorded: "interviews.interview_outcome_recorded",
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_event_round_trips() {
            let events = [
                InterviewEvent::Scheduled,
                InterviewEvent::Rescheduled,
                InterviewEvent::Cancelled,
                InterviewEvent::OutcomeRecorded,
            ];
            for event in &events {
                let (event_type, context) = event.encode().unwrap();
                assert_eq!(&InterviewEvent::decode(event_type, context).unwrap(), event);
            }
            assert_eq!(events.len(), InterviewEventKind::ALL.len());
        }
    }
}
