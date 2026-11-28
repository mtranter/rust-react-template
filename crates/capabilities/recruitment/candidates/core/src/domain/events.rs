/// What happened to a [`Candidate`](super::Candidate), as its transitions decide; the
/// service announces each one as the matching `candidates_api` event.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateEvent {
    Registered,
    Updated,
}
