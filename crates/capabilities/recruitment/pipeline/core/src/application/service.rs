use super::events;
use super::{
    ApplicationFilter, ApplicationListing, ApplicationRepository, ApplicationSortKey,
    EventPublisher, Expected, ListQuery, Listed, Transactions, Version, Versioned,
};
use crate::domain::{
    Application, ApplicationAction, ApplicationId, CreateApplication, MoveApplication,
};
use app_authz::{Authorizer, Plan, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use candidates_api::CandidateDirectory;
use jobs_api::JobDirectory;
use std::sync::Arc;

#[derive(Clone)]
pub struct ApplicationService {
    repo: Arc<dyn ApplicationRepository>,
    candidates: Arc<dyn CandidateDirectory>,
    jobs: Arc<dyn JobDirectory>,
    publisher: Arc<dyn EventPublisher>,
    transactions: Arc<dyn Transactions>,
    clock: Arc<dyn Clock>,
    authorizer: Arc<Authorizer>,
}

impl ApplicationService {
    pub fn new(
        repo: Arc<dyn ApplicationRepository>,
        candidates: Arc<dyn CandidateDirectory>,
        jobs: Arc<dyn JobDirectory>,
        publisher: Arc<dyn EventPublisher>,
        transactions: Arc<dyn Transactions>,
        clock: Arc<dyn Clock>,
        authorizer: Arc<Authorizer>,
    ) -> Self {
        Self {
            repo,
            candidates,
            jobs,
            publisher,
            transactions,
            clock,
            authorizer,
        }
    }

    /// Asked first in every use case, before anything is loaded or begun. A
    /// `Where` plan (a scope) is checked against the application once it is
    /// loaded ([`load_for`](Self::load_for)).
    fn authorize(&self, principal: &Principal, action: ApplicationAction) -> AppResult<Plan> {
        self.authorizer.authorize::<Application>(principal, action)
    }

    pub async fn create(
        &self,
        principal: &Principal,
        cmd: CreateApplication,
    ) -> AppResult<ApplicationListing> {
        self.authorize(principal, ApplicationAction::Create)?;
        let (application, event) =
            Application::create(ApplicationId::new(), cmd, self.clock.now())?;
        if !self.candidates.exists(application.candidate_id()).await? {
            return Err(AppError::invalid_field("candidateId", "no such candidate"));
        }
        if self.jobs.client_of(application.job_id()).await?.is_none() {
            return Err(AppError::invalid_field("jobId", "no such job"));
        }
        let mut tx = self.transactions.begin().await?;
        let version = self.repo.save(&mut tx, &application, Expected::New).await?;
        self.publisher
            .publish(&mut tx, events::pending(&application, version, event))
            .await?;
        tx.commit().await?;
        self.with_names(Versioned {
            entity: application,
            version,
        })
        .await
    }

    /// `expected` is the version the caller last read (from `If-Match`).
    pub async fn move_to(
        &self,
        principal: &Principal,
        cmd: MoveApplication,
        expected: Version,
    ) -> AppResult<ApplicationListing> {
        let plan = self.authorize(principal, ApplicationAction::Move)?;
        // Load first so a missing application is a not-found rather than a
        // stale-version conflict; the version check itself is atomic in the
        // repository's update.
        let mut application = self
            .load_for(principal, &plan, cmd.application_id)
            .await?
            .entity;
        let event = application.move_to(cmd, self.clock.now())?;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .repo
            .save(&mut tx, &application, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::pending(&application, version, event))
            .await?;
        tx.commit().await?;
        self.with_names(Versioned {
            entity: application,
            version,
        })
        .await
    }

    pub async fn get(
        &self,
        principal: &Principal,
        id: ApplicationId,
    ) -> AppResult<ApplicationListing> {
        let plan = self.authorize(principal, ApplicationAction::View)?;
        let application = self.load_for(principal, &plan, id).await?;
        self.with_names(application).await
    }

    /// With its candidate's name and job's title from their modules, `None`
    /// for one they no longer have.
    async fn with_names(
        &self,
        application: Versioned<Application>,
    ) -> AppResult<ApplicationListing> {
        let candidate_id = application.entity.candidate_id();
        let job_id = application.entity.job_id();
        let mut names = self.candidates.names(&[candidate_id]).await?;
        let mut titles = self.jobs.titles(&[job_id]).await?;
        Ok(ApplicationListing {
            application,
            candidate_name: names.remove(&candidate_id),
            job_title: titles.remove(&job_id),
        })
    }

    /// The application, if `plan` allows it: checked before any domain
    /// action, so one the principal may not see is not found, and one they may
    /// see but not change is forbidden.
    async fn load_for(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: ApplicationId,
    ) -> AppResult<Versioned<Application>> {
        let application = self
            .repo
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("application"))?;
        self.authorizer
            .check(principal, plan, &application.entity)?;
        Ok(application)
    }

    pub async fn list(
        &self,
        principal: &Principal,
        query: ListQuery<ApplicationSortKey>,
        filter: ApplicationFilter,
    ) -> AppResult<Listed<ApplicationListing>> {
        let rows = self
            .authorizer
            .rows::<Application>(principal, ApplicationAction::List)?;
        self.repo.list(&query, &filter, &rows).await
    }
}
