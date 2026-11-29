// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::PlacementService;
use crate::db::{
    COPY_CANDIDATES, COPY_CLIENTS, CandidateRows, ClientRows, PgPlacementRepository,
    PgRevenueReports, migrations,
};
use crate::domain::Placement;
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_db::Projecting;
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use candidates_api::CandidateDirectory;
use candidates_api::events::v1::CandidateTopic;
use clients_api::ClientDirectory;
use clients_api::events::v1::ClientTopic;
use jobs_api::JobDirectory;
use pipeline_api::events::v1::StageChanged;
use placements_api::events::v1::PlacementTopic;
use std::sync::Arc;

pub struct PlacementsProvider(PlacementService);

fn service(
    ctx: &Context,
    candidates: Arc<dyn CandidateDirectory>,
    jobs: Arc<dyn JobDirectory>,
    clients: Arc<dyn ClientDirectory>,
) -> PlacementService {
    PlacementService::new(
        Arc::new(PgPlacementRepository::new(ctx.pool())),
        candidates,
        jobs,
        clients,
        Arc::new(PgRevenueReports::new(ctx.pool())),
        ctx.publisher(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    )
}

pub fn provider(
    ctx: &Context,
    candidates: Arc<dyn CandidateDirectory>,
    jobs: Arc<dyn JobDirectory>,
    clients: Arc<dyn ClientDirectory>,
) -> PlacementsProvider {
    PlacementsProvider(service(ctx, candidates, jobs, clients))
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

/// What the worker runs for placements: the copies of candidates' and clients'
/// names, which lists sort by, from the earliest, and the placing of each application moved to
/// `placed`, from the latest (a fact, not history to replay).
pub fn handlers(
    ctx: &Context,
    candidates: Arc<dyn CandidateDirectory>,
    jobs: Arc<dyn JobDirectory>,
    clients: Arc<dyn ClientDirectory>,
) -> Handlers {
    Handlers::new()
        .project::<CandidateTopic>(COPY_CANDIDATES, CandidateRows)
        .project::<ClientTopic>(COPY_CLIENTS, ClientRows)
        .on::<StageChanged>(
            "placements.place_placed_applications",
            service(ctx, candidates, jobs, clients),
        )
}

/// `candidates`, `jobs` and `clients` are those modules' `directory`, passed
/// in by the server (ADR 0008).
pub fn module(
    candidates: fn(&Context) -> Arc<dyn CandidateDirectory>,
    jobs: fn(&Context) -> Arc<dyn JobDirectory>,
    clients: fn(&Context) -> Arc<dyn ClientDirectory>,
) -> Module {
    let module =
        Module::new(move |ctx: &Context| provider(ctx, candidates(ctx), jobs(ctx), clients(ctx)))
            .with_policies(policies)
            .performing(OPERATIONS)
            .publishes::<PlacementTopic>()
            .with_handlers(move |ctx| handlers(ctx, candidates(ctx), jobs(ctx), clients(ctx)))
            .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
