use super::events;
use super::{
    EventPublisher, Expected, JobFilter, JobListing, JobRepository, JobSortKey, ListQuery, Listed,
    Transactions, Version, Versioned,
};
use crate::domain::{Job, JobAction, JobId, OpenJob, UpdateJob};
use app_authz::{Authorizer, Plan, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use std::sync::Arc;

#[derive(Clone)]
pub struct JobService {
    pub(super) repo: Arc<dyn JobRepository>,
    publisher: Arc<dyn EventPublisher>,
    transactions: Arc<dyn Transactions>,
    clock: Arc<dyn Clock>,
    authorizer: Arc<Authorizer>,
}

impl JobService {
    pub fn new(
        repo: Arc<dyn JobRepository>,
        publisher: Arc<dyn EventPublisher>,
        transactions: Arc<dyn Transactions>,
        clock: Arc<dyn Clock>,
        authorizer: Arc<Authorizer>,
    ) -> Self {
        Self {
            repo,
            publisher,
            transactions,
            clock,
            authorizer,
        }
    }

    /// Asked first in every use case, before anything is loaded or begun. A
    /// `Where` plan (a scope) is checked against the job once it is loaded
    /// ([`load_for`](Self::load_for)).
    fn authorize(&self, principal: &Principal, action: JobAction) -> AppResult<Plan> {
        self.authorizer.authorize::<Job>(principal, action)
    }

    pub async fn open(&self, principal: &Principal, cmd: OpenJob) -> AppResult<JobListing> {
        self.authorize(principal, JobAction::Create)?;
        let (job, event) = Job::open(JobId::new(), cmd, self.clock.now())?;
        let mut tx = self.transactions.begin().await?;
        let version = self.repo.save(&mut tx, &job, Expected::New).await?;
        self.publisher
            .publish(&mut tx, events::pending(&job, version, event))
            .await?;
        tx.commit().await?;
        self.with_client_name(Versioned {
            entity: job,
            version,
        })
        .await
    }

    /// `expected` is the version the caller last read (from `If-Match`).
    pub async fn update(
        &self,
        principal: &Principal,
        cmd: UpdateJob,
        expected: Version,
    ) -> AppResult<JobListing> {
        let plan = self.authorize(principal, JobAction::Update)?;
        // Load first so a missing job is a not-found rather than a stale-version
        // conflict; the version check itself is atomic in the repository's update.
        let mut job = self.load_for(principal, &plan, cmd.job_id).await?.entity;
        let event = job.update(cmd)?;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .repo
            .save(&mut tx, &job, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::pending(&job, version, event))
            .await?;
        tx.commit().await?;
        self.with_client_name(Versioned {
            entity: job,
            version,
        })
        .await
    }

    pub async fn get(&self, principal: &Principal, id: JobId) -> AppResult<JobListing> {
        let plan = self.authorize(principal, JobAction::View)?;
        let job = self.load_for(principal, &plan, id).await?;
        self.with_client_name(job).await
    }

    async fn with_client_name(&self, job: Versioned<Job>) -> AppResult<JobListing> {
        let client_name = self.repo.client_name(job.entity.client_id()).await?;
        Ok(JobListing { job, client_name })
    }

    /// The job, if `plan` allows it: checked before any domain action, so a
    /// job the principal may not see is not found, and one they may see but
    /// not change is forbidden.
    async fn load_for(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: JobId,
    ) -> AppResult<Versioned<Job>> {
        let job = self
            .repo
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("job"))?;
        self.authorizer.check(principal, plan, &job.entity)?;
        Ok(job)
    }

    pub async fn list(
        &self,
        principal: &Principal,
        query: ListQuery<JobSortKey>,
        filter: JobFilter,
    ) -> AppResult<Listed<JobListing>> {
        let rows = self.authorizer.rows::<Job>(principal, JobAction::List)?;
        self.repo.list(&query, &filter, &rows).await
    }
}
