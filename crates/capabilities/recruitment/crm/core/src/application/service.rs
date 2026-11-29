use super::{
    ActivityRepository, DeferredJobs, EventPublisher, LeadRepository, Subjects, TaskRepository,
    Transactions,
};
use app_authz::{Authorizer, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use std::sync::Arc;

/// What every crm use case needs whichever root it saves.
#[derive(Clone)]
pub struct Shared {
    pub publisher: Arc<dyn EventPublisher>,
    pub transactions: Arc<dyn Transactions>,
    pub clock: Arc<dyn Clock>,
    pub authorizer: Arc<Authorizer>,
}

/// The activity root's use cases, and finding a subject to log against.
#[derive(Clone)]
pub struct ActivityService {
    pub(super) activities: Arc<dyn ActivityRepository>,
    pub(super) subjects: Arc<dyn Subjects>,
    pub(super) publisher: Arc<dyn EventPublisher>,
    pub(super) transactions: Arc<dyn Transactions>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) authorizer: Arc<Authorizer>,
}

impl ActivityService {
    pub fn new(
        activities: Arc<dyn ActivityRepository>,
        subjects: Arc<dyn Subjects>,
        shared: Shared,
    ) -> Self {
        Self {
            activities,
            subjects,
            publisher: shared.publisher,
            transactions: shared.transactions,
            clock: shared.clock,
            authorizer: shared.authorizer,
        }
    }
}

/// The task root's use cases, including announcing one due.
#[derive(Clone)]
pub struct TaskService {
    pub(super) tasks: Arc<dyn TaskRepository>,
    pub(super) deferred: Arc<dyn DeferredJobs>,
    pub(super) publisher: Arc<dyn EventPublisher>,
    pub(super) transactions: Arc<dyn Transactions>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) authorizer: Arc<Authorizer>,
}

impl TaskService {
    pub fn new(
        tasks: Arc<dyn TaskRepository>,
        deferred: Arc<dyn DeferredJobs>,
        shared: Shared,
    ) -> Self {
        Self {
            tasks,
            deferred,
            publisher: shared.publisher,
            transactions: shared.transactions,
            clock: shared.clock,
            authorizer: shared.authorizer,
        }
    }
}

/// The lead root's use cases.
#[derive(Clone)]
pub struct LeadService {
    pub(super) leads: Arc<dyn LeadRepository>,
    pub(super) publisher: Arc<dyn EventPublisher>,
    pub(super) transactions: Arc<dyn Transactions>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) authorizer: Arc<Authorizer>,
}

impl LeadService {
    pub fn new(leads: Arc<dyn LeadRepository>, shared: Shared) -> Self {
        Self {
            leads,
            publisher: shared.publisher,
            transactions: shared.transactions,
            clock: shared.clock,
            authorizer: shared.authorizer,
        }
    }
}

/// crm's three services, handed to its endpoints as one `Data`.
#[derive(Clone)]
pub struct CrmServices {
    pub activities: ActivityService,
    pub tasks: TaskService,
    pub leads: LeadService,
}

/// The signed-in recruiter's subject, which records name as who logged or
/// owns them.
pub(super) fn subject_of(principal: &Principal) -> AppResult<String> {
    principal
        .id()
        .map(str::to_string)
        .ok_or_else(|| AppError::validation("only a signed-in user can do this"))
}
