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
use candidates_api::CandidateDirectory;
use candidates_api::events::v1::CandidateTopic;
use interviews_api::events::v1::InterviewTopic;
use jobs_api::JobDirectory;
use jobs_api::events::v1::JobTopic;
use pipeline_api::ApplicationDirectory;
use pipeline_api::events::v1::ApplicationTopic;
use std::sync::Arc;

pub struct InterviewsProvider(InterviewService);

/// What interviews' use cases decide and show by: the pipeline, candidates and
/// jobs modules' directories.
pub struct Providers {
    pub applications: Arc<dyn ApplicationDirectory>,
    pub candidates: Arc<dyn CandidateDirectory>,
    pub jobs: Arc<dyn JobDirectory>,
}

fn service(ctx: &Context, providers: Providers) -> InterviewService {
    InterviewService::new(
        Arc::new(PgInterviewRepository::new(ctx.pool())),
        providers.applications,
        providers.candidates,
        providers.jobs,
        ctx.publisher(),
        ctx.transactions(),
        ctx.clock(),
        ctx.authorizer(),
    )
}

pub fn provider(ctx: &Context, providers: Providers) -> InterviewsProvider {
    InterviewsProvider(service(ctx, providers))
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
/// candidates' names and jobs' titles that lists filter and sort by, each from
/// the earliest its topic holds.
pub fn handlers(_ctx: &Context) -> Handlers {
    Handlers::new()
        .project::<ApplicationTopic>(COPY_APPLICATIONS, ApplicationRows)
        .project::<CandidateTopic>(COPY_CANDIDATES, CandidateRows)
        .project::<JobTopic>(COPY_JOBS, JobRows)
}

/// `applications`, `candidates` and `jobs` are the pipeline, candidates and jobs
/// modules' `directory`, passed in by the server (ADR 0008).
pub fn module(
    applications: fn(&Context) -> Arc<dyn ApplicationDirectory>,
    candidates: fn(&Context) -> Arc<dyn CandidateDirectory>,
    jobs: fn(&Context) -> Arc<dyn JobDirectory>,
) -> Module {
    let module = Module::new(move |ctx: &Context| {
        let providers = Providers {
            applications: applications(ctx),
            candidates: candidates(ctx),
            jobs: jobs(ctx),
        };
        provider(ctx, providers)
    })
    .with_policies(policies)
    .performing(OPERATIONS)
    .publishes::<InterviewTopic>()
    .with_handlers(handlers)
    .with_migrations(migrations());
    #[cfg(feature = "seed")]
    let module = module.with_seed(|ctx| async move { crate::seed::standard(&ctx.pool()).await });
    module
}
