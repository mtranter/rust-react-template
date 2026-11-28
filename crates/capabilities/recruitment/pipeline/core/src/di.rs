// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::ApplicationService;
use crate::db::{PgApplicationRepository, migrations};
use crate::domain::Application;
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use pipeline_api::events::v1::ApplicationTopic;
use std::sync::Arc;

pub struct PipelineProvider(ApplicationService);

pub fn provider(ctx: &Context) -> PipelineProvider {
    PipelineProvider(ApplicationService::new(
        Arc::new(PgApplicationRepository::new(ctx.pool())),
        ctx.publisher(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    ))
}

/// The pipeline module's `application` resource, and what `user` and `admin` are
/// granted by default (ADR 0040). Add a scope (a derived role
/// whose `parentRoles` is `["*"]`) to grant an action on some pipeline only.
pub fn policies() -> PoliciesBuilder {
    Policies::builder("pipeline")
        .capability(policy_file!("../../capability.yaml"))
        .resource::<Application>(policy_file!("policies/application.yaml"))
        .default_grants(policy_file!("policies/default_grants.yaml"))
        .labels(policy_file!("policies/labels.yaml"))
}

impl Provide for PipelineProvider {
    type Data = ApplicationService;

    fn build(self) -> ApplicationService {
        self.0
    }
}

/// What the worker runs for pipeline: the projection keeping its search copy,
/// from the earliest its own topic holds.
pub fn handlers(_ctx: &Context) -> Handlers {
    Handlers::new()
}

pub fn module() -> Module {
    let module = Module::new(provider)
        .with_policies(policies)
        .performing(OPERATIONS)
        .publishes::<ApplicationTopic>()
        .with_handlers(handlers)
        .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
