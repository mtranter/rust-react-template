/// What happened to a [`Job`](super::Job), as its transitions decide; the
/// service announces each one as the matching `jobs_api` event.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobEvent {
    Opened,
    Updated,
}
