// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::PlacementService;
use crate::db::{
    COPY_CANDIDATES, COPY_CLIENTS, COPY_JOBS, CandidateRows, ClientRows, JobRows,
    PgPlacementRepository, PgPlacementSources, PgRevenueReports, migrations,
};
use crate::domain::Placement;
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_db::Projecting;
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use candidates_api::events::v1::CandidateTopic;
use clients_api::events::v1::ClientTopic;
use jobs_api::events::v1::JobTopic;
use pipeline_api::events::v1::StageChanged;
use placements_api::events::v1::PlacementTopic;
use std::sync::Arc;

pub struct PlacementsProvider(PlacementService);

fn service(ctx: &Context) -> PlacementService {
    PlacementService::new(
        Arc::new(PgPlacementRepository::new(ctx.pool())),
        Arc::new(PgPlacementSources),
        Arc::new(PgRevenueReports::new(ctx.pool())),
        ctx.publisher(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    )
}

pub fn provider(ctx: &Context) -> PlacementsProvider {
    PlacementsProvider(service(ctx))
}

/// The placements module's `placement` resource, and what `user` and `admin` are
/// granted by default (ADR 0040). Add a scope (a derived role
/// whose `parentRoles` is `["*"]`) to grant an action on some placements only.
pub fn policies() -> PoliciesBuilder {
    Policies::builder("placements")
        .capability(policy_file!("../../capability.yaml"))
        .resource::<Placement>(policy_file!("policies/placement.yaml"))
        .default_grants(policy_file!("policies/default_grants.yaml"))
        .labels(policy_file!("policies/labels.yaml"))
}

impl Provide for PlacementsProvider {
    type Data = PlacementService;

    fn build(self) -> PlacementService {
        self.0
    }
}

/// What the worker runs for placements: the copies of candidates, jobs and
/// clients, from the earliest, and the placing of each application moved to
/// `placed`, from the latest (a fact, not history to replay).
pub fn handlers(ctx: &Context) -> Handlers {
    Handlers::new()
        .project::<CandidateTopic>(COPY_CANDIDATES, CandidateRows)
        .project::<JobTopic>(COPY_JOBS, JobRows)
        .project::<ClientTopic>(COPY_CLIENTS, ClientRows)
        .on::<StageChanged>("placements.place_placed_applications", service(ctx))
}

pub fn module() -> Module {
    let module = Module::new(provider)
        .with_policies(policies)
        .performing(OPERATIONS)
        .publishes::<PlacementTopic>()
        .with_handlers(handlers)
        .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
