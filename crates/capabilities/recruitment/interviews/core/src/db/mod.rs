//! The layer-wide `allow` below covers every file in `db/`.

#![allow(clippy::disallowed_types)]

mod copies;
mod migrations;
mod repository;

pub use copies::{
    ApplicationRows, COPY_APPLICATIONS, COPY_CANDIDATES, COPY_JOBS, CandidateRows, JobRows,
};
pub use migrations::{MIGRATOR, SCHEMA, migrations};
pub use repository::{InterviewColumns, PgInterviewRepository};
