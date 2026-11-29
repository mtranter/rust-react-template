use super::events;
use super::{
    EventPublisher, Expected, ListQuery, Listed, PlacementFilter, PlacementListing,
    PlacementRepository, PlacementSortKey, RevenueReport, RevenueReports, Transactions, Tx,
    Version,
};
use crate::domain::{
    MakePlacement, Placement, PlacementAction, PlacementId, PlacementTerms, UpdatePlacement,
};
use app_authz::{Authorizer, Plan, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use candidates_api::CandidateDirectory;
use chrono::NaiveDate;
use clients_api::ClientDirectory;
use jobs_api::JobDirectory;
use pipeline_api::events::v1::Application;
use std::sync::Arc;
use uuid::Uuid;

/// The stage after which an application is placed; it is final.
const PLACED: &str = "placed";

#[derive(Clone)]
pub struct PlacementService {
    repo: Arc<dyn PlacementRepository>,
    candidates: Arc<dyn CandidateDirectory>,
    jobs: Arc<dyn JobDirectory>,
    clients: Arc<dyn ClientDirectory>,
    reports: Arc<dyn RevenueReports>,
    publisher: Arc<dyn EventPublisher>,
    transactions: Arc<dyn Transactions>,
    clock: Arc<dyn Clock>,
    authorizer: Arc<Authorizer>,
}

impl PlacementService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        repo: Arc<dyn PlacementRepository>,
        candidates: Arc<dyn CandidateDirectory>,
        jobs: Arc<dyn JobDirectory>,
        clients: Arc<dyn ClientDirectory>,
        reports: Arc<dyn RevenueReports>,
        publisher: Arc<dyn EventPublisher>,
        transactions: Arc<dyn Transactions>,
        clock: Arc<dyn Clock>,
        authorizer: Arc<Authorizer>,
    ) -> Self {
        Self {
            repo,
            candidates,
            jobs,
            clients,
            reports,
            publisher,
            transactions,
            clock,
            authorizer,
        }
    }

    /// Asked first in every use case, before anything is loaded or begun. A
    /// `Where` plan (a scope) is checked against the placement once it is loaded
    /// ([`load_for`](Self::load_for)).
    fn authorize(&self, principal: &Principal, action: PlacementAction) -> AppResult<Plan> {
        self.authorizer.authorize::<Placement>(principal, action)
    }

    /// Makes the placement of an application that has just been placed, at
    /// its salary and its job's client's fee rate as their modules have them
    /// now. Once per application: a redelivery, or an application not placed,
    /// changes nothing. Fails, to be retried and then dead-lettered, when the
    /// job or its client doesn't exist.
    pub async fn place(
        &self,
        principal: &Principal,
        tx: &mut Tx,
        application: &Application,
    ) -> AppResult<()> {
        self.authorize(principal, PlacementAction::Make)?;
        if application.stage != PLACED || self.repo.of_application(application.id).await?.is_some()
        {
            return Ok(());
        }
        let salary = application.salary.ok_or_else(|| {
            AppError::internal(std::io::Error::other(format!(
                "placed application {} has no salary",
                application.id
            )))
        })?;
        let client_id = self
            .jobs
            .client_of(application.job_id)
            .await?
            .ok_or_else(|| missing("job", application.job_id))?;
        let fee_basis_points = self
            .clients
            .fee_basis_points(client_id)
            .await?
            .ok_or_else(|| missing("client", client_id))?;
        let now = self.clock.now();
        let (placement, event) = Placement::make(
            PlacementId::new(),
            MakePlacement {
                terms: PlacementTerms {
                    application_id: application.id,
                    candidate_id: application.candidate_id,
                    job_id: application.job_id,
                    client_id,
                    salary,
                    fee_basis_points,
                    placed_on: now.date_naive(),
                },
            },
            now,
        )
        .map_err(AppError::internal)?;
        let version = self.repo.save(tx, &placement, Expected::New).await?;
        self.publisher
            .publish(tx, events::pending(&placement, version, event))
            .await
    }

    /// `expected` is the version the caller last read (from `If-Match`).
    pub async fn update(
        &self,
        principal: &Principal,
        cmd: UpdatePlacement,
        expected: Version,
    ) -> AppResult<PlacementListing> {
        let plan = self.authorize(principal, PlacementAction::Update)?;
        // Load first so a missing placement is a not-found rather than a stale-version
        // conflict; the version check itself is atomic in the repository's update.
        let mut current = self.load_for(principal, &plan, cmd.placement_id).await?;
        let Some(event) = current.entity.update(cmd)? else {
            if current.version != expected {
                return Err(AppError::precondition_failed(
                    "the placement was modified by someone else",
                ));
            }
            return self.listing(current).await;
        };
        let placement = current.entity;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .repo
            .save(&mut tx, &placement, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::pending(&placement, version, event))
            .await?;
        tx.commit().await?;
        self.listing(super::Versioned {
            entity: placement,
            version,
        })
        .await
    }

    pub async fn get(&self, principal: &Principal, id: PlacementId) -> AppResult<PlacementListing> {
        let plan = self.authorize(principal, PlacementAction::View)?;
        let placement = self.load_for(principal, &plan, id).await?;
        self.listing(placement).await
    }

    /// With its candidate's, job's and client's names from their modules,
    /// `None` for one they no longer have.
    async fn listing(&self, placement: super::Versioned<Placement>) -> AppResult<PlacementListing> {
        let terms = placement.entity.terms();
        let (candidate, job, client) = (terms.candidate_id, terms.job_id, terms.client_id);
        Ok(PlacementListing {
            candidate_name: self
                .candidates
                .names(&[candidate])
                .await?
                .remove(&candidate),
            job_title: self.jobs.titles(&[job]).await?.remove(&job),
            client_name: self.clients.names(&[client]).await?.remove(&client),
            placement,
        })
    }

    /// The placement, if `plan` allows it: checked before any domain action, so a
    /// placement the principal may not see is not found, and one they may see but
    /// not change is forbidden.
    async fn load_for(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: PlacementId,
    ) -> AppResult<super::Versioned<Placement>> {
        let placement = self
            .repo
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("placement"))?;
        self.authorizer.check(principal, plan, &placement.entity)?;
        Ok(placement)
    }

    pub async fn list(
        &self,
        principal: &Principal,
        query: ListQuery<PlacementSortKey>,
        filter: PlacementFilter,
    ) -> AppResult<Listed<PlacementListing>> {
        let rows = self
            .authorizer
            .rows::<Placement>(principal, PlacementAction::List)?;
        let mut listed = self.repo.list(&query, &filter, &rows).await?;
        let jobs: Vec<Uuid> = listed
            .items
            .iter()
            .map(|l| l.placement.entity.terms().job_id)
            .collect();
        let titles = self.jobs.titles(&jobs).await?;
        for listing in &mut listed.items {
            let job = listing.placement.entity.terms().job_id;
            listing.job_title = titles.get(&job).cloned();
        }
        Ok(listed)
    }

    pub async fn revenue(
        &self,
        principal: &Principal,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
    ) -> AppResult<RevenueReport> {
        // Totals have no rows for a scope to filter by, so a scoped report is
        // refused rather than count placements the caller may not see.
        if self.authorize(principal, PlacementAction::Report)? != Plan::Allowed {
            return Err(AppError::Forbidden);
        }
        if let (Some(from), Some(to)) = (from, to)
            && from > to
        {
            return Err(AppError::invalid_field("from", "must not be after `to`"));
        }
        self.reports.revenue(from, to).await
    }
}

fn missing(what: &str, id: Uuid) -> AppError {
    AppError::internal(std::io::Error::other(format!(
        "the placed application's {what} {id} doesn't exist"
    )))
}
