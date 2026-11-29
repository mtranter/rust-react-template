// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::CandidateService;
use crate::db::{PgCandidateRepository, migrations};
use crate::domain::Candidate;
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use candidates_api::CandidateDirectory;
use candidates_api::events::v1::CandidateTopic;
use std::sync::Arc;

pub struct CandidatesProvider(CandidateService);

fn service(ctx: &Context) -> CandidateService {
    CandidateService::new(
        Arc::new(PgCandidateRepository::new(ctx.pool())),
        ctx.publisher(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    )
}

pub fn provider(ctx: &Context) -> CandidatesProvider {
    CandidatesProvider(service(ctx))
}

/// What other modules decide and show by, passed to theirs by the server.
pub fn directory(ctx: &Context) -> Arc<dyn CandidateDirectory> {
    Arc::new(service(ctx))
}

/// The candidates module's `candidate` resource, and what `user` and `admin` are
/// granted by default (ADR 0040). Add a scope (a derived role
/// whose `parentRoles` is `["*"]`) to grant an action on some candidates only.
pub fn policies() -> PoliciesBuilder {
    Policies::builder("candidates")
        .capability(policy_file!("../../capability.yaml"))
        .resource::<Candidate>(policy_file!("policies/candidate.yaml"))
        .default_grants(policy_file!("policies/default_grants.yaml"))
        .labels(policy_file!("policies/labels.yaml"))
}

impl Provide for CandidatesProvider {
    type Data = CandidateService;

    fn build(self) -> CandidateService {
        self.0
    }
}

/// What the worker runs for candidates: nothing yet. Other modules keep their own
/// projections of `CandidateTopic`.
pub fn handlers(_ctx: &Context) -> Handlers {
    Handlers::new()
}

pub fn module() -> Module {
    let module = Module::new(provider)
        .with_policies(policies)
        .performing(OPERATIONS)
        .publishes::<CandidateTopic>()
        .with_handlers(handlers)
        .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
