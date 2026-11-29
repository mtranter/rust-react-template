//! What other modules may know of `candidates` (ADR 0008). Candidates are referred to
//! by plain `Uuid`: `CandidateId` stays private to the candidates domain.

mod directory;
pub mod events;

pub use directory::CandidateDirectory;
