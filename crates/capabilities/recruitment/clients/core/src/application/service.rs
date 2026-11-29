use super::events;
use super::{
    ClientMatch, ClientRepository, ClientSearch, ClientSortKey, EventPublisher, Expected,
    ListQuery, Listed, PageRequest, Transactions, Version, Versioned,
};
use crate::domain::{
    Client, ClientAction, ClientDetails, ClientId, ContactId, CreateClient, UpdateClient,
};
use app_authz::{Authorizer, Plan, Principal};
use app_domain::Clock;
use app_error::{AppError, AppResult};
use std::sync::Arc;

#[derive(Clone)]
pub struct ClientService {
    pub(super) repo: Arc<dyn ClientRepository>,
    search: Arc<dyn ClientSearch>,
    publisher: Arc<dyn EventPublisher>,
    transactions: Arc<dyn Transactions>,
    clock: Arc<dyn Clock>,
    authorizer: Arc<Authorizer>,
}

impl ClientService {
    pub fn new(
        repo: Arc<dyn ClientRepository>,
        search: Arc<dyn ClientSearch>,
        publisher: Arc<dyn EventPublisher>,
        transactions: Arc<dyn Transactions>,
        clock: Arc<dyn Clock>,
        authorizer: Arc<Authorizer>,
    ) -> Self {
        Self {
            repo,
            search,
            publisher,
            transactions,
            clock,
            authorizer,
        }
    }

    /// Asked first in every use case, before anything is loaded or begun. A
    /// `Where` plan (a scope) is checked against the client once it is loaded
    /// ([`load_for`](Self::load_for)).
    fn authorize(&self, principal: &Principal, action: ClientAction) -> AppResult<Plan> {
        self.authorizer.authorize::<Client>(principal, action)
    }

    pub async fn create(
        &self,
        principal: &Principal,
        cmd: CreateClient,
    ) -> AppResult<Versioned<Client>> {
        self.authorize(principal, ClientAction::Create)?;
        let cmd = CreateClient {
            details: with_contact_ids(cmd.details),
        };
        let (client, event) = Client::create(ClientId::new(), cmd, self.clock.now())?;
        let mut tx = self.transactions.begin().await?;
        let version = self.repo.save(&mut tx, &client, Expected::New).await?;
        self.publisher
            .publish(&mut tx, events::pending(&client, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: client,
            version,
        })
    }

    /// Replaces the client's details and contacts. `expected` is the version
    /// the caller last read (from `If-Match`).
    pub async fn update(
        &self,
        principal: &Principal,
        cmd: UpdateClient,
        expected: Version,
    ) -> AppResult<Versioned<Client>> {
        let plan = self.authorize(principal, ClientAction::Update)?;
        // Load first so a missing client is a not-found rather than a stale-version
        // conflict; the version check itself is atomic in the repository's update.
        let mut client = self.load_for(principal, &plan, cmd.client_id).await?.entity;
        let event = client.update(UpdateClient {
            client_id: cmd.client_id,
            details: with_contact_ids(cmd.details),
        })?;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .repo
            .save(&mut tx, &client, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::pending(&client, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: client,
            version,
        })
    }

    pub async fn get(&self, principal: &Principal, id: ClientId) -> AppResult<Versioned<Client>> {
        let plan = self.authorize(principal, ClientAction::View)?;
        self.load_for(principal, &plan, id).await
    }

    /// The client, if `plan` allows it: checked before any domain action, so a
    /// client the principal may not see is not found, and one they may see but
    /// not change is forbidden.
    async fn load_for(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: ClientId,
    ) -> AppResult<Versioned<Client>> {
        let client = self
            .repo
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("client"))?;
        self.authorizer.check(principal, plan, &client.entity)?;
        Ok(client)
    }

    pub async fn list(
        &self,
        principal: &Principal,
        query: ListQuery<ClientSortKey>,
    ) -> AppResult<Listed<Versioned<Client>>> {
        let rows = self
            .authorizer
            .rows::<Client>(principal, ClientAction::List)?;
        self.repo.list(&query, &rows).await
    }

    /// From the search copy, so a write shows here once the worker has
    /// delivered its event, unlike [`get`](Self::get) and [`list`](Self::list).
    pub async fn search(
        &self,
        principal: &Principal,
        name: &str,
        page: PageRequest,
    ) -> AppResult<Listed<ClientMatch>> {
        // The copy has no columns for a scope to filter by, so a scoped search
        // is refused rather than shown rows the caller may not see.
        if self.authorize(principal, ClientAction::Search)? != Plan::Allowed {
            return Err(AppError::Forbidden);
        }
        self.search.search(name, page).await
    }
}

fn with_contact_ids(mut details: ClientDetails) -> ClientDetails {
    for contact in &mut details.contacts {
        contact.id.get_or_insert_with(ContactId::new);
    }
    details
}
