use super::service::subject_of;
use super::{
    CrmService, Expected, LeadFilter, LeadSortKey, ListQuery, Listed, Version, Versioned, events,
};
use crate::domain::{CrmError, Lead, LeadAction, LeadDetails, LeadEvent, LeadId, LeadStage};
use app_authz::{Plan, Principal};
use app_error::{AppError, AppResult};
use uuid::Uuid;

/// What a caller sends to open or edit a lead: with no owner, the caller owns it.
pub struct LeadInput {
    pub company: String,
    pub contact_name: Option<String>,
    pub contact_email: Option<String>,
    pub estimated_value: Option<i64>,
    pub owner: Option<String>,
    pub notes: String,
}

impl LeadInput {
    fn details(self, principal: &Principal) -> AppResult<LeadDetails> {
        let owner = match self.owner {
            Some(owner) if !owner.trim().is_empty() => owner,
            _ => subject_of(principal)?,
        };
        Ok(LeadDetails {
            company: self.company,
            contact_name: self.contact_name,
            contact_email: self.contact_email,
            estimated_value: self.estimated_value,
            owner,
            notes: self.notes,
        })
    }
}

impl CrmService {
    pub async fn open_lead(
        &self,
        principal: &Principal,
        input: LeadInput,
    ) -> AppResult<Versioned<Lead>> {
        self.authorizer
            .authorize::<Lead>(principal, LeadAction::Open)?;
        let (lead, event) = Lead::open(LeadId::new(), input.details(principal)?, self.clock.now())?;
        let mut tx = self.transactions.begin().await?;
        let version = self.leads.save(&mut tx, &lead, Expected::New).await?;
        self.publisher
            .publish(&mut tx, events::lead_pending(&lead, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: lead,
            version,
        })
    }

    pub async fn get_lead(&self, principal: &Principal, id: LeadId) -> AppResult<Versioned<Lead>> {
        let plan = self
            .authorizer
            .authorize::<Lead>(principal, LeadAction::View)?;
        self.load_lead(principal, &plan, id).await
    }

    pub async fn edit_lead(
        &self,
        principal: &Principal,
        id: LeadId,
        input: LeadInput,
        expected: Version,
    ) -> AppResult<Versioned<Lead>> {
        let plan = self
            .authorizer
            .authorize::<Lead>(principal, LeadAction::Edit)?;
        let details = input.details(principal)?;
        self.change_lead(principal, &plan, id, expected, |lead| lead.edit(details))
            .await
    }

    pub async fn move_lead(
        &self,
        principal: &Principal,
        id: LeadId,
        stage: LeadStage,
        expected: Version,
    ) -> AppResult<Versioned<Lead>> {
        let plan = self
            .authorizer
            .authorize::<Lead>(principal, LeadAction::Move)?;
        self.change_lead(principal, &plan, id, expected, |lead| lead.move_to(stage))
            .await
    }

    /// Links a won lead to the client the recruiter made for it in `clients`.
    /// The client isn't checked: crm's copy of clients may not have it yet.
    pub async fn convert_lead(
        &self,
        principal: &Principal,
        id: LeadId,
        client_id: Uuid,
        expected: Version,
    ) -> AppResult<Versioned<Lead>> {
        let plan = self
            .authorizer
            .authorize::<Lead>(principal, LeadAction::Convert)?;
        self.change_lead(principal, &plan, id, expected, |lead| {
            lead.convert(client_id)
        })
        .await
    }

    pub async fn list_leads(
        &self,
        principal: &Principal,
        filter: LeadFilter,
        query: ListQuery<LeadSortKey>,
    ) -> AppResult<Listed<Versioned<Lead>>> {
        let rows = self.authorizer.rows::<Lead>(principal, LeadAction::List)?;
        self.leads.list(&filter, &query, &rows).await
    }

    async fn change_lead(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: LeadId,
        expected: Version,
        change: impl FnOnce(&mut Lead) -> Result<LeadEvent, CrmError>,
    ) -> AppResult<Versioned<Lead>> {
        let mut lead = self.load_lead(principal, plan, id).await?.entity;
        let event = change(&mut lead)?;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .leads
            .save(&mut tx, &lead, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::lead_pending(&lead, version, event))
            .await?;
        tx.commit().await?;
        Ok(Versioned {
            entity: lead,
            version,
        })
    }

    async fn load_lead(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: LeadId,
    ) -> AppResult<Versioned<Lead>> {
        let lead = self
            .leads
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("lead"))?;
        self.authorizer.check(principal, plan, &lead.entity)?;
        Ok(lead)
    }
}
