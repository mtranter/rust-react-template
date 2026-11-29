// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::ClientService;
use crate::db::{PgClientRepository, PgClientSearch, SEARCH, SearchRows, migrations};
use crate::domain::Client;
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_db::Projecting;
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use clients_api::ClientDirectory;
use clients_api::events::v1::ClientTopic;
use std::sync::Arc;

pub struct ClientsProvider(ClientService);

fn service(ctx: &Context) -> ClientService {
    ClientService::new(
        Arc::new(PgClientRepository::new(ctx.pool())),
        Arc::new(PgClientSearch::new(ctx.pool())),
        ctx.publisher(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    )
}

pub fn provider(ctx: &Context) -> ClientsProvider {
    ClientsProvider(service(ctx))
}

/// What other modules decide and show by, passed to theirs by the server.
pub fn directory(ctx: &Context) -> Arc<dyn ClientDirectory> {
    Arc::new(service(ctx))
}

/// The clients module's `client` resource, and what `user` and `admin` are
/// granted by default (ADR 0040). Add a scope (a derived role
/// whose `parentRoles` is `["*"]`) to grant an action on some clients only.
pub fn policies() -> PoliciesBuilder {
    Policies::builder("clients")
        .capability(policy_file!("../../capability.yaml"))
        .resource::<Client>(policy_file!("policies/client.yaml"))
        .default_grants(policy_file!("policies/default_grants.yaml"))
        .labels(policy_file!("policies/labels.yaml"))
}

impl Provide for ClientsProvider {
    type Data = ClientService;

    fn build(self) -> ClientService {
        self.0
    }
}

/// What the worker runs for clients: the projection keeping its search copy,
/// from the earliest its own topic holds.
pub fn handlers(_ctx: &Context) -> Handlers {
    Handlers::new().project::<ClientTopic>(SEARCH, SearchRows)
}

pub fn module() -> Module {
    let module = Module::new(provider)
        .with_policies(policies)
        .performing(OPERATIONS)
        .publishes::<ClientTopic>()
        .with_handlers(handlers)
        .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
