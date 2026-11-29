mod application;
mod db;
mod di;
mod domain;
#[cfg(feature = "seed")]
pub mod seed;
mod web;

pub use db::{InterviewColumns, MIGRATOR, SCHEMA, migrations};
pub use di::{InterviewsProvider, Providers, handlers, module, policies, provider};
pub use domain::{
    Interview, InterviewError, InterviewId, InterviewKind, InterviewOutcome, InterviewStatus, Slot,
};
pub use web::InterviewsEndpoints;
