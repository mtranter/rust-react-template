// The composition root is where the pool meets the repository (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::InterviewService;
use crate::db::{
    ApplicationRows, COPY_APPLICATIONS, COPY_CANDIDATES, COPY_JOBS, CandidateRows, JobRows,
    PgInterviewRepository, migrations,
};
use crate::domain::Interview;
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_db::Projecting;
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use candidates_api::events::v1::CandidateTopic;
use interviews_api::events::v1::InterviewTopic;
use jobs_api::events::v1::JobTopic;
use pipeline_api::ApplicationDirectory;
use pipeline_api::events::v1::ApplicationTopic;
use std::sync::Arc;

pub struct InterviewsProvider(InterviewService);

fn service(ctx: &Context, applications: Arc<dyn ApplicationDirectory>) -> InterviewService {
    InterviewService::new(
        Arc::new(PgInterviewRepository::new(ctx.pool())),
        applications,
        ctx.publisher(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    )
}

pub fn provider(ctx: &Context, applications: Arc<dyn ApplicationDirectory>) -> InterviewsProvider {
    InterviewsProvider(service(ctx, applications))
}

/// The interviews module's `interview` resource, and what `user` and `admin` are
/// granted by default (ADR 0040). Add a scope (a derived role
/// whose `parentRoles` is `["*"]`) to grant an action on some interviews only.
pub fn policies() -> PoliciesBuilder {
    Policies::builder("interviews")
        .capability(policy_file!("../../capability.yaml"))
        .resource::<Interview>(policy_file!("policies/interview.yaml"))
        .default_grants(policy_file!("policies/default_grants.yaml"))
        .labels(policy_file!("policies/labels.yaml"))
}

impl Provide for InterviewsProvider {
    type Data = InterviewService;

    fn build(self) -> InterviewService {
        self.0
    }
}

/// What the worker runs for interviews: the copies of pipeline's applications,
/// candidates' names and jobs' titles, each from the earliest its topic holds.
pub fn handlers(_ctx: &Context) -> Handlers {
    Handlers::new()
        .project::<ApplicationTopic>(COPY_APPLICATIONS, ApplicationRows)
        .project::<CandidateTopic>(COPY_CANDIDATES, CandidateRows)
        .project::<JobTopic>(COPY_JOBS, JobRows)
}

/// `applications` is the pipeline module's `directory`, passed in by the server
/// (ADR 0008).
pub fn module(applications: fn(&Context) -> Arc<dyn ApplicationDirectory>) -> Module {
    let module = Module::new(move |ctx: &Context| provider(ctx, applications(ctx)))
        .with_policies(policies)
        .performing(OPERATIONS)
        .publishes::<InterviewTopic>()
        .with_handlers(handlers)
        .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
