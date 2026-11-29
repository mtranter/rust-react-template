mod application;
mod db;
mod di;
mod domain;
#[cfg(feature = "seed")]
pub mod seed;
mod web;

pub use db::{ClientColumns, MIGRATOR, SCHEMA, migrations};
pub use di::{ClientsProvider, directory, handlers, module, policies, provider};
pub use domain::{
    Client, ClientDetails, ClientError, ClientId, ContactDetails, CreateClient, UpdateClient,
};
pub use web::ClientsEndpoints;
