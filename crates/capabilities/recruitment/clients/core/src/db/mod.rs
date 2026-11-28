//! The layer-wide `allow` below covers every file in `db/`.

#![allow(clippy::disallowed_types)]

mod contacts;
mod migrations;
mod repository;
mod search;

pub use migrations::{MIGRATOR, SCHEMA, migrations};
pub use repository::{ClientColumns, PgClientRepository};
pub use search::{PgClientSearch, SEARCH, SearchRows};
