//! Ids, timestamps, and the version are plain strings so the generated TS client
//! stays dependency-free.

use crate::application::{ClientMatch, ClientSortKey, Versioned};
use crate::domain::{Client, ClientDetails, ClientStatus, Contact, ContactDetails, ContactId};
use app_error::AppError;
use app_persistence::{Direction, Sort};
use app_web::{ApiResult, SortParam};
use poem_openapi::{Enum, Object};

#[derive(Debug, Clone, Copy, Enum, Default)]
#[oai(rename_all = "camelCase")]
pub enum ClientStatusDto {
    #[default]
    Prospect,
    Active,
    Dormant,
}

impl From<ClientStatusDto> for ClientStatus {
    fn from(s: ClientStatusDto) -> Self {
        match s {
            ClientStatusDto::Prospect => Self::Prospect,
            ClientStatusDto::Active => Self::Active,
            ClientStatusDto::Dormant => Self::Dormant,
        }
    }
}

impl From<ClientStatus> for ClientStatusDto {
    fn from(s: ClientStatus) -> Self {
        match s {
            ClientStatus::Prospect => Self::Prospect,
            ClientStatus::Active => Self::Active,
            ClientStatus::Dormant => Self::Dormant,
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ContactRequest {
    /// The contact's id to keep an existing contact; omit for a new one.
    pub id: Option<String>,
    pub name: String,
    /// Their role at the client, e.g. "Head of Talent".
    pub title: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
}

/// A client's details, whole: an update replaces every field and the contacts.
#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ClientRequest {
    pub name: String,
    pub industry: Option<String>,
    pub website: Option<String>,
    /// The fee on a placement, in basis points of first-year salary (2000 is 20%).
    pub fee_basis_points: u32,
    /// Defaults to `prospect`.
    #[oai(default)]
    pub status: ClientStatusDto,
    /// The owning recruiter's user id (token subject).
    pub owner: Option<String>,
    #[oai(default)]
    pub notes: String,
    #[oai(default)]
    pub contacts: Vec<ContactRequest>,
}

impl ClientRequest {
    pub fn into_details(self) -> ApiResult<ClientDetails> {
        let contacts = self
            .contacts
            .into_iter()
            .enumerate()
            .map(|(index, c)| {
                let id = match c.id {
                    Some(raw) => Some(raw.parse::<ContactId>().map_err(|_| {
                        AppError::invalid_field(
                            format!("contacts[{index}].id"),
                            "invalid contact id",
                        )
                    })?),
                    None => None,
                };
                Ok(ContactDetails {
                    id,
                    name: c.name,
                    title: c.title,
                    email: c.email,
                    phone: c.phone,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        Ok(ClientDetails {
            name: self.name,
            industry: self.industry,
            website: self.website,
            fee_basis_points: self.fee_basis_points,
            status: self.status.into(),
            owner: self.owner,
            notes: self.notes,
            contacts,
        })
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ContactResponse {
    pub id: String,
    pub name: String,
    pub title: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
}

impl From<&Contact> for ContactResponse {
    fn from(c: &Contact) -> Self {
        Self {
            id: c.id().to_string(),
            name: c.name().to_string(),
            title: c.title().map(Into::into),
            email: c.email().map(Into::into),
            phone: c.phone().map(Into::into),
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ClientResponse {
    pub id: String,
    pub name: String,
    pub industry: Option<String>,
    pub website: Option<String>,
    pub fee_basis_points: u32,
    pub status: ClientStatusDto,
    pub owner: Option<String>,
    pub notes: String,
    pub contacts: Vec<ContactResponse>,
    pub created_at: String,
    /// Optimistic-concurrency version. Echo it back in `If-Match` to update this
    /// client; a stale value is refused with `412 Precondition Failed`. Also
    /// mirrored in the `ETag` response header for single-item reads.
    pub version: String,
}

impl From<Versioned<Client>> for ClientResponse {
    fn from(versioned: Versioned<Client>) -> Self {
        let Versioned { entity: c, version } = versioned;
        Self {
            id: c.id().to_string(),
            name: c.name().to_string(),
            industry: c.industry().map(Into::into),
            website: c.website().map(Into::into),
            fee_basis_points: c.fee_basis_points(),
            status: c.status().into(),
            owner: c.owner().map(Into::into),
            notes: c.notes().to_string(),
            contacts: c.contacts().iter().map(Into::into).collect(),
            created_at: c.created_at().to_rfc3339(),
            version: version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ClientMatchResponse {
    pub id: String,
    pub name: String,
}

impl From<ClientMatch> for ClientMatchResponse {
    fn from(m: ClientMatch) -> Self {
        Self {
            id: m.id.to_string(),
            name: m.name,
        }
    }
}

#[derive(Debug, Clone, Copy, Enum)]
pub enum ClientSort {
    #[oai(rename = "name")]
    NameAsc,
    #[oai(rename = "-name")]
    NameDesc,
    #[oai(rename = "createdAt")]
    CreatedAtAsc,
    #[oai(rename = "-createdAt")]
    CreatedAtDesc,
    #[oai(rename = "feeBasisPoints")]
    FeeAsc,
    #[oai(rename = "-feeBasisPoints")]
    FeeDesc,
}

impl SortParam for ClientSort {
    type Key = ClientSortKey;

    fn sort(self) -> Sort<ClientSortKey> {
        let (key, direction) = match self {
            Self::NameAsc => (ClientSortKey::Name, Direction::Asc),
            Self::NameDesc => (ClientSortKey::Name, Direction::Desc),
            Self::CreatedAtAsc => (ClientSortKey::CreatedAt, Direction::Asc),
            Self::CreatedAtDesc => (ClientSortKey::CreatedAt, Direction::Desc),
            Self::FeeAsc => (ClientSortKey::Fee, Direction::Asc),
            Self::FeeDesc => (ClientSortKey::Fee, Direction::Desc),
        };
        Sort { key, direction }
    }
}
