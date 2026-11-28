// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::{CrmService, TaskFallsDue};
use crate::db::{
    COPY_CANDIDATES, COPY_CLIENTS, CandidateRows, ClientRows, PgActivityRepository,
    PgLeadRepository, PgSubjects, PgTaskRepository, migrations,
};
use crate::domain::{Activity, Lead, Task};
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_db::Projecting;
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use candidates_api::events::v1::CandidateTopic;
use clients_api::events::v1::ClientTopic;
use crm_api::events::v1::{ActivityTopic, LeadTopic, TaskTopic};
use std::sync::Arc;

pub struct CrmProvider(CrmService);

fn service(ctx: &Context) -> CrmService {
    CrmService::new(
        Arc::new(PgActivityRepository::new(ctx.pool())),
        Arc::new(PgTaskRepository::new(ctx.pool())),
        Arc::new(PgLeadRepository::new(ctx.pool())),
        Arc::new(PgSubjects::new(ctx.pool())),
        ctx.publisher(),
        ctx.deferred_jobs(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    )
}

pub fn provider(ctx: &Context) -> CrmProvider {
    CrmProvider(service(ctx))
}

/// crm's `activity`, `task` and `lead` resources, and what `user` and `admin`
/// are granted by default (ADR 0040): every recruiter works every record.
pub fn policies() -> PoliciesBuilder {
    Policies::builder("crm")
        .capability(policy_file!("../../capability.yaml"))
        .resource::<Activity>(policy_file!("policies/activity.yaml"))
        .resource::<Task>(policy_file!("policies/task.yaml"))
        .resource::<Lead>(policy_file!("policies/lead.yaml"))
        .default_grants(policy_file!("policies/default_grants.yaml"))
        .labels(policy_file!("policies/labels.yaml"))
}

impl Provide for CrmProvider {
    type Data = CrmService;

    fn build(self) -> CrmService {
        self.0
    }
}

/// What the worker runs for crm: its copies of candidates and clients, from
/// the earliest their topics hold, and each task's `TaskDue`.
pub fn handlers(ctx: &Context) -> Handlers {
    Handlers::new()
        .project::<CandidateTopic>(COPY_CANDIDATES, CandidateRows)
        .project::<ClientTopic>(COPY_CLIENTS, ClientRows)
        .runs::<TaskFallsDue>(service(ctx))
}

pub fn module() -> Module {
    let module = Module::new(provider)
        .with_policies(policies)
        .performing(OPERATIONS)
        .publishes::<ActivityTopic>()
        .publishes::<TaskTopic>()
        .publishes::<LeadTopic>()
        .with_handlers(handlers)
        .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
