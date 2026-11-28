use super::CrmError;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubjectKind {
    Candidate,
    Client,
    Contact,
}

impl SubjectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Candidate => "candidate",
            Self::Client => "client",
            Self::Contact => "contact",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "candidate" => Some(Self::Candidate),
            "client" => Some(Self::Client),
            "contact" => Some(Self::Contact),
            _ => None,
        }
    }
}

/// What a CRM record is about: a candidate, a client, or one of a client's
/// contacts, by the owning module's id. Never checked against those modules:
/// a record outlives what it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subject {
    kind: SubjectKind,
    id: Uuid,
    client_id: Option<Uuid>,
}

impl Subject {
    pub fn new(kind: SubjectKind, id: Uuid, client_id: Option<Uuid>) -> Result<Self, CrmError> {
        match (kind, client_id) {
            (SubjectKind::Contact, None) => Err(CrmError::ContactWithoutClient),
            (SubjectKind::Candidate | SubjectKind::Client, Some(_)) => {
                Err(CrmError::ClientOnContactOnly)
            }
            _ => Ok(Self {
                kind,
                id,
                client_id,
            }),
        }
    }

    pub fn restore(kind: SubjectKind, id: Uuid, client_id: Option<Uuid>) -> Self {
        Self {
            kind,
            id,
            client_id,
        }
    }

    pub fn kind(&self) -> SubjectKind {
        self.kind
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn client_id(&self) -> Option<Uuid> {
        self.client_id
    }
}

pub(super) fn text(field: &'static str, raw: &str, max: usize) -> Result<String, CrmError> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(CrmError::Empty { field });
    }
    if value.chars().count() > max {
        return Err(CrmError::TooLong { field, max });
    }
    Ok(value.to_string())
}

pub(super) fn optional_text(
    field: &'static str,
    raw: Option<String>,
    max: usize,
) -> Result<Option<String>, CrmError> {
    match raw.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(value) => text(field, value, max).map(Some),
    }
}

pub(super) fn long_text(field: &'static str, raw: &str, max: usize) -> Result<String, CrmError> {
    let value = raw.trim();
    if value.chars().count() > max {
        return Err(CrmError::TooLong { field, max });
    }
    Ok(value.to_string())
}
