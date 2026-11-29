use super::events;
use super::{
    EventPublisher, Expected, InterviewFilter, InterviewListing, InterviewRepository,
    InterviewSortKey, ListQuery, Listed, Transactions, Version, Versioned,
};
use crate::domain::{
    CancelInterview, Interview, InterviewAction, InterviewEvent, InterviewId, RecordOutcome,
    RescheduleInterview, ScheduleInterview,
};
use app_authz::{Authorizer, Plan, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use candidates_api::CandidateDirectory;
use jobs_api::JobDirectory;
use pipeline_api::ApplicationDirectory;
use std::sync::Arc;

/// Stages pipeline never moves an application on from.
const FINAL_STAGES: &[&str] = &["placed", "rejected"];

#[derive(Clone)]
pub struct InterviewService {
    repo: Arc<dyn InterviewRepository>,
    applications: Arc<dyn ApplicationDirectory>,
    candidates: Arc<dyn CandidateDirectory>,
    jobs: Arc<dyn JobDirectory>,
    publisher: Arc<dyn EventPublisher>,
    transactions: Arc<dyn Transactions>,
    clock: Arc<dyn Clock>,
    authorizer: Arc<Authorizer>,
}

impl InterviewService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        repo: Arc<dyn InterviewRepository>,
        applications: Arc<dyn ApplicationDirectory>,
        candidates: Arc<dyn CandidateDirectory>,
        jobs: Arc<dyn JobDirectory>,
        publisher: Arc<dyn EventPublisher>,
        transactions: Arc<dyn Transactions>,
        clock: Arc<dyn Clock>,
        authorizer: Arc<Authorizer>,
    ) -> Self {
        Self {
            repo,
            applications,
            candidates,
            jobs,
            publisher,
            transactions,
            clock,
            authorizer,
        }
    }

    /// Asked first in every use case, before anything is loaded or begun. A
    /// `Where` plan (a scope) is checked against the interview once it is loaded
    /// ([`load_for`](Self::load_for)).
    fn authorize(&self, principal: &Principal, action: InterviewAction) -> AppResult<Plan> {
        self.authorizer.authorize::<Interview>(principal, action)
    }

    /// The application must be one pipeline has and still open.
    pub async fn schedule(
        &self,
        principal: &Principal,
        cmd: ScheduleInterview,
    ) -> AppResult<InterviewListing> {
        self.authorize(principal, InterviewAction::Schedule)?;
        let application = self
            .applications
            .application(cmd.application_id)
            .await?
            .ok_or_else(|| AppError::invalid_field("applicationId", "no such application"))?;
        if FINAL_STAGES.contains(&application.stage.as_str()) {
            return Err(AppError::invalid_field(
                "applicationId",
                format!("the application is {}", application.stage),
            ));
        }
        let (interview, event) = Interview::schedule(InterviewId::new(), cmd, self.clock.now())?;
        let interview = self.save(interview, Expected::New, event).await?;
        self.listing(interview).await
    }

    pub async fn reschedule(
        &self,
        principal: &Principal,
        cmd: RescheduleInterview,
        expected: Version,
    ) -> AppResult<InterviewListing> {
        let plan = self.authorize(principal, InterviewAction::Reschedule)?;
        let mut interview = self
            .load_for(principal, &plan, cmd.interview_id)
            .await?
            .entity;
        let event = interview.reschedule(cmd)?;
        let saved = self
            .save(interview, Expected::Version(expected), event)
            .await?;
        self.listing(saved).await
    }

    pub async fn cancel(
        &self,
        principal: &Principal,
        cmd: CancelInterview,
        expected: Version,
    ) -> AppResult<InterviewListing> {
        let plan = self.authorize(principal, InterviewAction::Cancel)?;
        let mut interview = self
            .load_for(principal, &plan, cmd.interview_id)
            .await?
            .entity;
        let event = interview.cancel(cmd)?;
        let saved = self
            .save(interview, Expected::Version(expected), event)
            .await?;
        self.listing(saved).await
    }

    pub async fn record_outcome(
        &self,
        principal: &Principal,
        cmd: RecordOutcome,
        expected: Version,
    ) -> AppResult<InterviewListing> {
        let plan = self.authorize(principal, InterviewAction::RecordOutcome)?;
        let mut interview = self
            .load_for(principal, &plan, cmd.interview_id)
            .await?
            .entity;
        let event = interview.record_outcome(cmd)?;
        let saved = self
            .save(interview, Expected::Version(expected), event)
            .await?;
        self.listing(saved).await
    }

    async fn save(
        &self,
        interview: Interview,
        expected: Expected,
        event: InterviewEvent,
    ) -> AppResult<Versioned<Interview>> {
        let mut tx = self.transactions.begin().await?;
        let version = self.repo.save(&mut tx, &interview, expected).await?;
        self.publisher
            .publish(&mut tx, events::pending(&interview, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: interview,
            version,
        })
    }

    pub async fn get(&self, principal: &Principal, id: InterviewId) -> AppResult<InterviewListing> {
        let plan = self.authorize(principal, InterviewAction::View)?;
        let interview = self.load_for(principal, &plan, id).await?;
        self.listing(interview).await
    }

    /// With its application's candidate and job, and their names, from their
    /// modules; each `None` for one they no longer have.
    async fn listing(&self, interview: Versioned<Interview>) -> AppResult<InterviewListing> {
        let Some(a) = self
            .applications
            .application(interview.entity.application_id())
            .await?
        else {
            return Ok(InterviewListing {
                interview,
                candidate_id: None,
                job_id: None,
                candidate_name: None,
                job_title: None,
            });
        };
        Ok(InterviewListing {
            interview,
            candidate_id: Some(a.candidate_id),
            job_id: Some(a.job_id),
            candidate_name: self
                .candidates
                .names(&[a.candidate_id])
                .await?
                .remove(&a.candidate_id),
            job_title: self.jobs.titles(&[a.job_id]).await?.remove(&a.job_id),
        })
    }

    /// The interview, if `plan` allows it: checked before any domain action, so an
    /// interview the principal may not see is not found, and one they may see but
    /// not change is forbidden.
    async fn load_for(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: InterviewId,
    ) -> AppResult<Versioned<Interview>> {
        let interview = self
            .repo
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("interview"))?;
        self.authorizer.check(principal, plan, &interview.entity)?;
        Ok(interview)
    }

    pub async fn list(
        &self,
        principal: &Principal,
        query: ListQuery<InterviewSortKey>,
        filter: InterviewFilter,
    ) -> AppResult<Listed<InterviewListing>> {
        let rows = self
            .authorizer
            .rows::<Interview>(principal, InterviewAction::List)?;
        self.repo.list(&query, &filter, &rows).await
    }
}
