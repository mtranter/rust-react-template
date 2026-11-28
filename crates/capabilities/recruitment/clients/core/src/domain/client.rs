use super::{
    ClientDetails, ClientError, ClientEvent, ClientId, ClientStatus, Contact, CreateClient,
    UpdateClient,
};
use chrono::{DateTime, Utc};
use std::collections::HashSet;

const MAX_NAME_LEN: usize = 200;
const MAX_FIELD_LEN: usize = 500;
const MAX_NOTES_LEN: usize = 10_000;
const MAX_CONTACTS: usize = 50;
/// 100% of first-year salary.
pub const MAX_FEE_BASIS_POINTS: u32 = 10_000;

/// A hiring company the agency recruits for, its fee agreement and its contacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    id: ClientId,
    name: String,
    industry: Option<String>,
    website: Option<String>,
    fee_basis_points: u32,
    status: ClientStatus,
    owner: Option<String>,
    notes: String,
    contacts: Vec<Contact>,
    created_at: DateTime<Utc>,
}

struct Valid {
    name: String,
    industry: Option<String>,
    website: Option<String>,
    fee_basis_points: u32,
    status: ClientStatus,
    owner: Option<String>,
    notes: String,
    contacts: Vec<Contact>,
}

impl Client {
    /// Every contact in `cmd` must carry an id: the service mints the new ones.
    pub fn create(
        id: ClientId,
        cmd: CreateClient,
        now: DateTime<Utc>,
    ) -> Result<(Self, ClientEvent), ClientError> {
        let v = validate(cmd.details)?;
        let client = Self {
            id,
            name: v.name,
            industry: v.industry,
            website: v.website,
            fee_basis_points: v.fee_basis_points,
            status: v.status,
            owner: v.owner,
            notes: v.notes,
            contacts: v.contacts,
            created_at: now,
        };
        Ok((client, ClientEvent::Created))
    }

    /// Replaces every detail and the contacts. On error the client is left unchanged.
    pub fn update(&mut self, cmd: UpdateClient) -> Result<ClientEvent, ClientError> {
        let v = validate(cmd.details)?;
        self.name = v.name;
        self.industry = v.industry;
        self.website = v.website;
        self.fee_basis_points = v.fee_basis_points;
        self.status = v.status;
        self.owner = v.owner;
        self.notes = v.notes;
        self.contacts = v.contacts;
        Ok(ClientEvent::Updated)
    }

    /// Skips invariants: for repositories rebuilding persisted state only.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: ClientId,
        name: String,
        industry: Option<String>,
        website: Option<String>,
        fee_basis_points: u32,
        status: ClientStatus,
        owner: Option<String>,
        notes: String,
        contacts: Vec<Contact>,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            name,
            industry,
            website,
            fee_basis_points,
            status,
            owner,
            notes,
            contacts,
            created_at,
        }
    }

    pub fn id(&self) -> ClientId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn industry(&self) -> Option<&str> {
        self.industry.as_deref()
    }

    pub fn website(&self) -> Option<&str> {
        self.website.as_deref()
    }

    pub fn fee_basis_points(&self) -> u32 {
        self.fee_basis_points
    }

    pub fn status(&self) -> ClientStatus {
        self.status
    }

    /// The recruiter who owns the relationship: a token subject.
    pub fn owner(&self) -> Option<&str> {
        self.owner.as_deref()
    }

    pub fn notes(&self) -> &str {
        &self.notes
    }

    pub fn contacts(&self) -> &[Contact] {
        &self.contacts
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

fn validate(d: ClientDetails) -> Result<Valid, ClientError> {
    let name = d.name.trim();
    if name.is_empty() {
        return Err(ClientError::EmptyName);
    }
    if name.len() > MAX_NAME_LEN {
        return Err(ClientError::NameTooLong { max: MAX_NAME_LEN });
    }
    if d.fee_basis_points > MAX_FEE_BASIS_POINTS {
        return Err(ClientError::FeeOutOfRange {
            max: MAX_FEE_BASIS_POINTS,
        });
    }
    if d.notes.len() > MAX_NOTES_LEN {
        return Err(ClientError::FieldTooLong {
            field: "notes",
            max: MAX_NOTES_LEN,
        });
    }
    if d.contacts.len() > MAX_CONTACTS {
        return Err(ClientError::TooManyContacts { max: MAX_CONTACTS });
    }
    let mut seen = HashSet::new();
    let mut contacts = Vec::with_capacity(d.contacts.len());
    for (index, c) in d.contacts.into_iter().enumerate() {
        let id = c.id.expect("the service gives every contact an id");
        if !seen.insert(id) {
            return Err(ClientError::DuplicateContact { index });
        }
        let name = c.name.trim();
        if name.is_empty() {
            return Err(ClientError::ContactWithoutName { index });
        }
        let email = optional(c.email, "email")?;
        if let Some(email) = &email
            && !looks_like_email(email)
        {
            return Err(ClientError::InvalidContactEmail { index });
        }
        contacts.push(Contact::restore(
            id,
            bounded(name, "contacts.name")?,
            optional(c.title, "title")?,
            email,
            optional(c.phone, "phone")?,
        ));
    }
    Ok(Valid {
        name: name.to_string(),
        industry: optional(d.industry, "industry")?,
        website: optional(d.website, "website")?,
        fee_basis_points: d.fee_basis_points,
        status: d.status,
        owner: optional(d.owner, "owner")?,
        notes: d.notes.trim().to_string(),
        contacts,
    })
}

fn bounded(value: &str, field: &'static str) -> Result<String, ClientError> {
    if value.len() > MAX_FIELD_LEN {
        return Err(ClientError::FieldTooLong {
            field,
            max: MAX_FIELD_LEN,
        });
    }
    Ok(value.to_string())
}

fn optional(raw: Option<String>, field: &'static str) -> Result<Option<String>, ClientError> {
    match raw.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(value) => bounded(value, field).map(Some),
    }
}

fn looks_like_email(value: &str) -> bool {
    matches!(value.split_once('@'), Some((local, domain)) if !local.is_empty() && domain.contains('.'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ContactDetails, ContactId};

    fn details(name: &str) -> ClientDetails {
        ClientDetails {
            name: name.into(),
            fee_basis_points: 2000,
            ..Default::default()
        }
    }

    fn contact(name: &str, email: Option<&str>) -> ContactDetails {
        ContactDetails {
            id: Some(ContactId::new()),
            name: name.into(),
            email: email.map(Into::into),
            ..Default::default()
        }
    }

    fn create(d: ClientDetails) -> Result<Client, ClientError> {
        Client::create(ClientId::new(), CreateClient { details: d }, Utc::now()).map(|(c, _)| c)
    }

    #[test]
    fn create_trims_and_bounds_the_name() {
        assert_eq!(create(details("  First ")).unwrap().name(), "First");
        assert_eq!(create(details("   ")), Err(ClientError::EmptyName));
        assert_eq!(
            create(details(&"x".repeat(MAX_NAME_LEN + 1))),
            Err(ClientError::NameTooLong { max: MAX_NAME_LEN })
        );
    }

    #[test]
    fn the_fee_is_at_most_the_whole_salary() {
        let mut d = details("Acme");
        d.fee_basis_points = MAX_FEE_BASIS_POINTS + 1;
        assert_eq!(
            create(d),
            Err(ClientError::FeeOutOfRange {
                max: MAX_FEE_BASIS_POINTS
            })
        );
    }

    #[test]
    fn blank_optional_fields_are_absent() {
        let mut d = details("Acme");
        d.industry = Some("  ".into());
        assert_eq!(create(d).unwrap().industry(), None);
    }

    #[test]
    fn contacts_need_a_name_and_a_plausible_email() {
        let mut d = details("Acme");
        d.contacts = vec![contact("Ann", Some("ann@acme.io")), contact(" ", None)];
        assert_eq!(
            create(d.clone()),
            Err(ClientError::ContactWithoutName { index: 1 })
        );
        d.contacts[1] = contact("Bob", Some("bob"));
        assert_eq!(
            create(d),
            Err(ClientError::InvalidContactEmail { index: 1 })
        );
    }

    #[test]
    fn a_rejected_update_leaves_the_client_unchanged() {
        let mut client = create(details("First")).unwrap();
        let before = client.clone();
        let result = client.update(UpdateClient {
            client_id: client.id(),
            details: details(""),
        });
        assert_eq!(result, Err(ClientError::EmptyName));
        assert_eq!(client, before);
    }

    #[test]
    fn each_transition_says_what_happened() {
        let (mut client, created) = Client::create(
            ClientId::new(),
            CreateClient {
                details: details("A"),
            },
            Utc::now(),
        )
        .unwrap();
        let updated = client.update(UpdateClient {
            client_id: client.id(),
            details: details("B"),
        });
        assert_eq!(created, ClientEvent::Created);
        assert_eq!(updated, Ok(ClientEvent::Updated));
    }
}
