mod application;
mod db;
mod di;
mod domain;
#[cfg(feature = "seed")]
pub mod seed;
mod web;

pub use db::{CandidateColumns, MIGRATOR, SCHEMA, migrations};
pub use di::{CandidatesProvider, directory, handlers, module, policies, provider};
pub use domain::{Candidate, CandidateId, CandidateStatus, RemotePreference, Seniority};
pub use web::CandidatesEndpoints;
