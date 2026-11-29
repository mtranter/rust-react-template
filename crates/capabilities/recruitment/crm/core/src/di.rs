// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::{
    ActivityService, CrmServices, LeadService, Shared, TaskFallsDue, TaskService,
};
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

pub struct CrmProvider(CrmServices);

fn shared(ctx: &Context) -> Shared {
    Shared {
        publisher: ctx.publisher(),
        transactions: ctx.transactions(),
        clock: ctx.clock(),
        authorizer: ctx.authorizer(),
    }
}

fn tasks(ctx: &Context) -> TaskService {
    TaskService::new(
        Arc::new(PgTaskRepository::new(ctx.pool())),
        ctx.deferred_jobs(),
        shared(ctx),
    )
}

fn services(ctx: &Context) -> CrmServices {
    CrmServices {
        activities: ActivityService::new(
            Arc::new(PgActivityRepository::new(ctx.pool())),
            Arc::new(PgSubjects::new(ctx.pool())),
            shared(ctx),
        ),
        tasks: tasks(ctx),
        leads: LeadService::new(Arc::new(PgLeadRepository::new(ctx.pool())), shared(ctx)),
    }
}

pub fn provider(ctx: &Context) -> CrmProvider {
    CrmProvider(services(ctx))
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
    type Data = CrmServices;

    fn build(self) -> CrmServices {
        self.0
    }
}

/// What the worker runs for crm: its copies of candidates and clients, from
/// the earliest their topics hold, and each task's `TaskDue`.
pub fn handlers(ctx: &Context) -> Handlers {
    Handlers::new()
        .project::<CandidateTopic>(COPY_CANDIDATES, CandidateRows)
        .project::<ClientTopic>(COPY_CLIENTS, ClientRows)
        .runs::<TaskFallsDue>(tasks(ctx))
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
