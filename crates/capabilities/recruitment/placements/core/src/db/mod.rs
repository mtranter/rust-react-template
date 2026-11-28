//! The layer-wide `allow` below covers every file in `db/`.

#![allow(clippy::disallowed_types)]

mod copies;
mod migrations;
mod repository;
mod revenue;

pub use copies::{
    COPIES, COPY_CANDIDATES, COPY_CLIENTS, COPY_JOBS, CandidateRows, ClientRows, JobRows,
    PgPlacementSources,
};
pub use migrations::{MIGRATOR, SCHEMA, migrations};
pub use repository::{PgPlacementRepository, PlacementColumns};
pub use revenue::PgRevenueReports;
