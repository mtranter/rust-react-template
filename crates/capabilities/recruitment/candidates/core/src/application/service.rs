use super::events;
use super::{
    CandidateFilter, CandidateRepository, CandidateSortKey, EventPublisher, Expected, ListQuery,
    Listed, Transactions, Version, Versioned,
};
use crate::domain::{Candidate, CandidateAction, CandidateId, RegisterCandidate, UpdateCandidate};
use app_authz::{Authorizer, Plan, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use std::sync::Arc;

#[derive(Clone)]
pub struct CandidateService {
    pub(super) repo: Arc<dyn CandidateRepository>,
    publisher: Arc<dyn EventPublisher>,
    transactions: Arc<dyn Transactions>,
    clock: Arc<dyn Clock>,
    authorizer: Arc<Authorizer>,
}

impl CandidateService {
    pub fn new(
        repo: Arc<dyn CandidateRepository>,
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

    fn authorize(&self, principal: &Principal, action: CandidateAction) -> AppResult<Plan> {
        self.authorizer.authorize::<Candidate>(principal, action)
    }

    pub async fn register(
        &self,
        principal: &Principal,
        cmd: RegisterCandidate,
    ) -> AppResult<Versioned<Candidate>> {
        self.authorize(principal, CandidateAction::Create)?;
        let (candidate, event) = Candidate::register(CandidateId::new(), cmd, self.clock.now())?;
        let mut tx = self.transactions.begin().await?;
        let version = self.repo.save(&mut tx, &candidate, Expected::New).await?;
        self.publisher
            .publish(&mut tx, events::pending(&candidate, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: candidate,
            version,
        })
    }

    /// `expected` is the version the caller last read (from `If-Match`).
    pub async fn update(
        &self,
        principal: &Principal,
        cmd: UpdateCandidate,
        expected: Version,
    ) -> AppResult<Versioned<Candidate>> {
        let plan = self.authorize(principal, CandidateAction::Update)?;
        // Load first so a missing candidate is a not-found rather than a stale-version
        // conflict; the version check itself is atomic in the repository's update.
        let mut candidate = self
            .load_for(principal, &plan, cmd.candidate_id)
            .await?
            .entity;
        let event = candidate.update(cmd)?;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .repo
            .save(&mut tx, &candidate, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::pending(&candidate, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: candidate,
            version,
        })
    }

    pub async fn get(
        &self,
        principal: &Principal,
        id: CandidateId,
    ) -> AppResult<Versioned<Candidate>> {
        let plan = self.authorize(principal, CandidateAction::View)?;
        self.load_for(principal, &plan, id).await
    }

    async fn load_for(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: CandidateId,
    ) -> AppResult<Versioned<Candidate>> {
        let candidate = self
            .repo
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("candidate"))?;
        self.authorizer.check(principal, plan, &candidate.entity)?;
        Ok(candidate)
    }

    pub async fn list(
        &self,
        principal: &Principal,
        query: ListQuery<CandidateSortKey>,
        filter: CandidateFilter,
    ) -> AppResult<Listed<Versioned<Candidate>>> {
        let rows = self
            .authorizer
            .rows::<Candidate>(principal, CandidateAction::List)?;
        self.repo.list(&query, &filter, &rows).await
    }
}
