//! What other modules may know of `jobs` (ADR 0008). Jobs are referred to
//! by plain `Uuid`: `JobId` stays private to the jobs domain.

mod directory;
pub mod events;

pub use directory::JobDirectory;
