use super::events;
use super::{
    ApplicationRepository, ApplicationSortKey, EventPublisher,
    Expected, ListQuery, Listed, Transactions, Version, Versioned,
};
use crate::domain::{
    Application, ApplicationAction, ApplicationId, CreateApplication, RenameApplication,
};
use app_authz::{Authorizer, Plan, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use std::sync::Arc;

#[derive(Clone)]
pub struct ApplicationService {
    repo: Arc<dyn ApplicationRepository>,
    publisher: Arc<dyn EventPublisher>,
    transactions: Arc<dyn Transactions>,
    clock: Arc<dyn Clock>,
    authorizer: Arc<Authorizer>,
}

impl ApplicationService {
    pub fn new(
        repo: Arc<dyn ApplicationRepository>,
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
    /// `Where` plan (a scope) is checked against the application once it is loaded
    /// ([`load_for`](Self::load_for)).
    fn authorize(&self, principal: &Principal, action: ApplicationAction) -> AppResult<Plan> {
        self.authorizer.authorize::<Application>(principal, action)
    }

    pub async fn create(
        &self,
        principal: &Principal,
        cmd: CreateApplication,
    ) -> AppResult<Versioned<Application>> {
        self.authorize(principal, ApplicationAction::Create)?;
        let (application, event) =
            Application::create(ApplicationId::new(), cmd, self.clock.now())?;
        let mut tx = self.transactions.begin().await?;
        let version = self.repo.save(&mut tx, &application, Expected::New).await?;
        self.publisher
            .publish(&mut tx, events::pending(&application, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: application,
            version,
        })
    }

    /// `expected` is the version the caller last read (from `If-Match`).
    pub async fn rename(
        &self,
        principal: &Principal,
        cmd: RenameApplication,
        expected: Version,
    ) -> AppResult<Versioned<Application>> {
        let plan = self.authorize(principal, ApplicationAction::Rename)?;
        // Load first so a missing application is a not-found rather than a stale-version
        // conflict; the version check itself is atomic in the repository's update.
        let mut application = self
            .load_for(principal, &plan, cmd.application_id)
            .await?
            .entity;
        let event = application.rename(cmd)?;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .repo
            .save(&mut tx, &application, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::pending(&application, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: application,
            version,
        })
    }

    pub async fn get(
        &self,
        principal: &Principal,
        id: ApplicationId,
    ) -> AppResult<Versioned<Application>> {
        let plan = self.authorize(principal, ApplicationAction::View)?;
        self.load_for(principal, &plan, id).await
    }

    /// The application, if `plan` allows it: checked before any domain action, so a
    /// application the principal may not see is not found, and one they may see but
    /// not change is forbidden.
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
    ) -> AppResult<Listed<Versioned<Application>>> {
        let rows = self
            .authorizer
            .rows::<Application>(principal, ApplicationAction::List)?;
        self.repo.list(&query, &rows).await
    }
}
