mod application;
mod db;
mod di;
mod domain;
#[cfg(feature = "seed")]
pub mod seed;
mod web;

pub use db::{MIGRATOR, PlacementColumns, SCHEMA, migrations};
pub use di::{PlacementsProvider, handlers, module, policies, provider};
pub use domain::{Placement, PlacementId, PlacementStatus};
pub use web::PlacementsEndpoints;
