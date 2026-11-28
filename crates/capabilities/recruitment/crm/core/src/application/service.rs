use super::{
    ActivityRepository, DeferredJobs, EventPublisher, LeadRepository, Subjects, TaskRepository,
    Transactions,
};
use app_authz::{Authorizer, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use std::sync::Arc;

/// One service for crm's three roots, each use case in the file of its root.
#[derive(Clone)]
pub struct CrmService {
    pub(super) activities: Arc<dyn ActivityRepository>,
    pub(super) tasks: Arc<dyn TaskRepository>,
    pub(super) leads: Arc<dyn LeadRepository>,
    pub(super) subjects: Arc<dyn Subjects>,
    pub(super) publisher: Arc<dyn EventPublisher>,
    pub(super) deferred: Arc<dyn DeferredJobs>,
    pub(super) transactions: Arc<dyn Transactions>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) authorizer: Arc<Authorizer>,
}

impl CrmService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        activities: Arc<dyn ActivityRepository>,
        tasks: Arc<dyn TaskRepository>,
        leads: Arc<dyn LeadRepository>,
        subjects: Arc<dyn Subjects>,
        publisher: Arc<dyn EventPublisher>,
        deferred: Arc<dyn DeferredJobs>,
        transactions: Arc<dyn Transactions>,
        clock: Arc<dyn Clock>,
        authorizer: Arc<Authorizer>,
    ) -> Self {
        Self {
            activities,
            tasks,
            leads,
            subjects,
            publisher,
            deferred,
            transactions,
            clock,
            authorizer,
        }
    }
}

/// The signed-in recruiter's subject, which records name as who logged or
/// owns them.
pub(super) fn subject_of(principal: &Principal) -> AppResult<String> {
    principal
        .id()
        .map(str::to_string)
        .ok_or_else(|| AppError::validation("only a signed-in user can do this"))
}
