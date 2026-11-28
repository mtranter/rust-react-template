//! The layer-wide `allow` below covers every file in `db/`.

#![allow(clippy::disallowed_types)]

mod clients;
mod migrations;
mod repository;

pub use clients::{COPY_CLIENTS, ClientRows};
pub use migrations::{MIGRATOR, SCHEMA, migrations};
pub use repository::{JobColumns, PgJobRepository};
