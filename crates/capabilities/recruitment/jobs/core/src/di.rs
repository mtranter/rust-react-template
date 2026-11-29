// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::JobService;
use crate::db::{COPY_CLIENTS, ClientRows, PgJobRepository, migrations};
use crate::domain::Job;
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_db::Projecting;
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use clients_api::events::v1::ClientTopic;
use jobs_api::JobDirectory;
use jobs_api::events::v1::JobTopic;
use std::sync::Arc;

pub struct JobsProvider(JobService);

fn service(ctx: &Context) -> JobService {
    JobService::new(
        Arc::new(PgJobRepository::new(ctx.pool())),
        ctx.publisher(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    )
}

pub fn provider(ctx: &Context) -> JobsProvider {
    JobsProvider(service(ctx))
}

/// What other modules decide and show by, passed to theirs by the server.
pub fn directory(ctx: &Context) -> Arc<dyn JobDirectory> {
    Arc::new(service(ctx))
}

/// The jobs module's `job` resource, and what `user` and `admin` are
/// granted by default (ADR 0040). Add a scope (a derived role
/// whose `parentRoles` is `["*"]`) to grant an action on some jobs only.
pub fn policies() -> PoliciesBuilder {
    Policies::builder("jobs")
        .capability(policy_file!("../../capability.yaml"))
        .resource::<Job>(policy_file!("policies/job.yaml"))
        .default_grants(policy_file!("policies/default_grants.yaml"))
        .labels(policy_file!("policies/labels.yaml"))
}

impl Provide for JobsProvider {
    type Data = JobService;

    fn build(self) -> JobService {
        self.0
    }
}

/// What the worker runs for jobs: the copy of clients' names, from the
/// earliest their topic holds.
pub fn handlers(_ctx: &Context) -> Handlers {
    Handlers::new().project::<ClientTopic>(COPY_CLIENTS, ClientRows)
}

pub fn module() -> Module {
    let module = Module::new(provider)
        .with_policies(policies)
        .performing(OPERATIONS)
        .publishes::<JobTopic>()
        .with_handlers(handlers)
        .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
