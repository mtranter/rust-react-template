/// What happened to an [`Interview`](super::Interview), as its transitions decide; the
/// service announces each one as the matching `interviews_api` event.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterviewEvent {
    Scheduled,
    Rescheduled,
    Cancelled,
    OutcomeRecorded,
}
