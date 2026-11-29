//! What other modules may know of `pipeline` (ADR 0008). Applications are referred
//! to by plain `Uuid`: `ApplicationId` stays private to the pipeline domain.

mod directory;
pub mod events;

pub use directory::{ApplicationDirectory, ApplicationRef};
