//! A read module (ADR 0010, 0036, 0058): the shell's action bar. One table of Search Entries,
//! each a record worth jumping to, kept from the topics of every Module that writes a
//! `SearchMapper` in its `-api` (the server lists them in [`Sources`]), and one operation,
//! `search_everything`, that finds those the caller may see on their own screens.

mod application;
mod db;
mod di;
mod web;

pub use db::Sources;
pub use db::migrations::migrations;
pub use di::{SearchProvider, handlers, module, policies, provider};
pub use web::SearchEndpoints;

/// For this module's tests: the plan of a query as `search_everything` runs it.
#[doc(hidden)]
pub mod testing {
    pub use crate::db::explain;
}
