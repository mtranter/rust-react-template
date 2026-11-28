use super::{InterviewId, InterviewKind, InterviewOutcome};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// When, how and with whom an interview happens, whole: a reschedule replaces it all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub kind: InterviewKind,
    pub scheduled_at: DateTime<Utc>,
    pub duration_minutes: i32,
    pub interviewers: Vec<String>,
    /// A room, an address or a call link.
    pub location: String,
}

#[derive(Debug, Clone)]
pub struct ScheduleInterview {
    pub application_id: Uuid,
    pub slot: Slot,
}

#[derive(Debug, Clone)]
pub struct RescheduleInterview {
    pub interview_id: InterviewId,
    pub slot: Slot,
}

#[derive(Debug, Clone)]
pub struct CancelInterview {
    pub interview_id: InterviewId,
}

#[derive(Debug, Clone)]
pub struct RecordOutcome {
    pub interview_id: InterviewId,
    pub outcome: InterviewOutcome,
    pub feedback: String,
}
