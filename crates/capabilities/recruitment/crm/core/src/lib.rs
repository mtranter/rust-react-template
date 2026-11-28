mod application;
mod db;
mod di;
mod domain;
#[cfg(feature = "seed")]
pub mod seed;
mod web;

pub use db::{ActivityColumns, LeadColumns, MIGRATOR, SCHEMA, TaskColumns, migrations};
pub use di::{CrmProvider, handlers, module, policies, provider};
pub use domain::{Activity, ActivityId, CrmError, Lead, LeadId, Task, TaskId};
pub use web::CrmEndpoints;
