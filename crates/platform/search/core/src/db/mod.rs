//! The layer-wide `allow` below covers every file in `db/`.

#![allow(clippy::disallowed_types)]

mod embedding;
mod entries;
mod finder;
mod hidden;
pub mod migrations;
mod scope;

pub use embedding::{EmbedEntries, Embedding, Embeds};
pub use entries::Sources;
pub use finder::{PgFinder, explain};
pub use hidden::{HIDDEN_APPS, HiddenApps};
