use super::subject::{long_text, optional_text, text};
use super::{CrmError, LeadId};
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadStage {
    Prospect,
    Contacted,
    Meeting,
    Proposal,
    Won,
    Lost,
}

impl LeadStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Prospect => "prospect",
            Self::Contacted => "contacted",
            Self::Meeting => "meeting",
            Self::Proposal => "proposal",
            Self::Won => "won",
            Self::Lost => "lost",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "prospect" => Some(Self::Prospect),
            "contacted" => Some(Self::Contacted),
            "meeting" => Some(Self::Meeting),
            "proposal" => Some(Self::Proposal),
            "won" => Some(Self::Won),
            "lost" => Some(Self::Lost),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LeadDetails {
    pub company: String,
    pub contact_name: Option<String>,
    pub contact_email: Option<String>,
    pub estimated_value: Option<i64>,
    pub owner: String,
    pub notes: String,
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadEvent {
    Opened,
    Edited,
    StageChanged,
    Won,
    Lost,
    Converted,
}

/// A business-development opportunity with a prospect company, moved through
/// its stages until won or lost; a won one is converted once its client exists
/// in `clients`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lead {
    id: LeadId,
    company: String,
    contact_name: Option<String>,
    contact_email: Option<String>,
    estimated_value: Option<i64>,
    owner: String,
    notes: String,
    stage: LeadStage,
    client_id: Option<Uuid>,
    created_at: DateTime<Utc>,
}

impl Lead {
    pub fn open(
        id: LeadId,
        details: LeadDetails,
        now: DateTime<Utc>,
    ) -> Result<(Self, LeadEvent), CrmError> {
        let mut lead = Self {
            id,
            company: String::new(),
            contact_name: None,
            contact_email: None,
            estimated_value: None,
            owner: String::new(),
            notes: String::new(),
            stage: LeadStage::Prospect,
            client_id: None,
            created_at: now,
        };
        lead.apply(details)?;
        Ok((lead, LeadEvent::Opened))
    }

    /// On error the lead is left unchanged.
    pub fn edit(&mut self, details: LeadDetails) -> Result<LeadEvent, CrmError> {
        if self.client_id.is_some() {
            return Err(CrmError::AlreadyConverted);
        }
        let mut next = self.clone();
        next.apply(details)?;
        *self = next;
        Ok(LeadEvent::Edited)
    }

    /// Any stage may follow any other, so a lost lead can be revived, until
    /// it has been converted.
    pub fn move_to(&mut self, stage: LeadStage) -> Result<LeadEvent, CrmError> {
        if self.client_id.is_some() {
            return Err(CrmError::AlreadyConverted);
        }
        if self.stage == stage {
            return Err(CrmError::SameStage);
        }
        self.stage = stage;
        Ok(match stage {
            LeadStage::Won => LeadEvent::Won,
            LeadStage::Lost => LeadEvent::Lost,
            _ => LeadEvent::StageChanged,
        })
    }

    pub fn convert(&mut self, client_id: Uuid) -> Result<LeadEvent, CrmError> {
        if self.client_id.is_some() {
            return Err(CrmError::AlreadyConverted);
        }
        if self.stage != LeadStage::Won {
            return Err(CrmError::NotWon);
        }
        self.client_id = Some(client_id);
        Ok(LeadEvent::Converted)
    }

    fn apply(&mut self, details: LeadDetails) -> Result<(), CrmError> {
        if details.estimated_value.is_some_and(|v| v < 0) {
            return Err(CrmError::NegativeValue);
        }
        self.company = text("company", &details.company, 200)?;
        self.contact_name = optional_text("contactName", details.contact_name, 200)?;
        self.contact_email = optional_text("contactEmail", details.contact_email, 320)?;
        self.owner = text("owner", &details.owner, 200)?;
        self.notes = long_text("notes", &details.notes, 5_000)?;
        self.estimated_value = details.estimated_value;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: LeadId,
        company: String,
        contact_name: Option<String>,
        contact_email: Option<String>,
        estimated_value: Option<i64>,
        owner: String,
        notes: String,
        stage: LeadStage,
        client_id: Option<Uuid>,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            company,
            contact_name,
            contact_email,
            estimated_value,
            owner,
            notes,
            stage,
            client_id,
            created_at,
        }
    }

    pub fn id(&self) -> LeadId {
        self.id
    }
    pub fn company(&self) -> &str {
        &self.company
    }
    pub fn contact_name(&self) -> Option<&str> {
        self.contact_name.as_deref()
    }
    pub fn contact_email(&self) -> Option<&str> {
        self.contact_email.as_deref()
    }
    pub fn estimated_value(&self) -> Option<i64> {
        self.estimated_value
    }
    pub fn owner(&self) -> &str {
        &self.owner
    }
    pub fn notes(&self) -> &str {
        &self.notes
    }
    pub fn stage(&self) -> LeadStage {
        self.stage
    }
    pub fn client_id(&self) -> Option<Uuid> {
        self.client_id
    }
    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lead() -> Lead {
        Lead::open(
            LeadId::new(),
            LeadDetails {
                company: "Acme".into(),
                contact_name: None,
                contact_email: None,
                estimated_value: Some(20_000),
                owner: "alice".into(),
                notes: String::new(),
            },
            Utc::now(),
        )
        .unwrap()
        .0
    }

    #[test]
    fn a_lead_is_converted_only_once_won() {
        let mut l = lead();
        assert_eq!(l.stage(), LeadStage::Prospect);
        assert_eq!(l.convert(Uuid::new_v4()), Err(CrmError::NotWon));
        assert_eq!(l.move_to(LeadStage::Meeting), Ok(LeadEvent::StageChanged));
        assert_eq!(l.move_to(LeadStage::Won), Ok(LeadEvent::Won));
        assert_eq!(l.convert(Uuid::new_v4()), Ok(LeadEvent::Converted));
        assert_eq!(l.convert(Uuid::new_v4()), Err(CrmError::AlreadyConverted));
        assert_eq!(l.move_to(LeadStage::Lost), Err(CrmError::AlreadyConverted));
    }

    #[test]
    fn moving_to_the_same_stage_is_refused() {
        assert_eq!(
            lead().move_to(LeadStage::Prospect),
            Err(CrmError::SameStage)
        );
    }
}
