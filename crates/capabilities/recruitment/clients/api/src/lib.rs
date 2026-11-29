//! What other modules may know of `clients` (ADR 0008). Clients are referred to
//! by plain `Uuid`: `ClientId` stays private to the clients domain.

mod directory;
pub mod events;

pub use directory::ClientDirectory;
