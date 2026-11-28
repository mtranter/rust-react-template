use super::{ClientId, ClientStatus, ContactId};

/// A client's details as a caller states them, whole: an update replaces them all.
#[derive(Debug, Clone, Default)]
pub struct ClientDetails {
    pub name: String,
    pub industry: Option<String>,
    pub website: Option<String>,
    pub fee_basis_points: u32,
    pub status: ClientStatus,
    pub owner: Option<String>,
    pub notes: String,
    pub contacts: Vec<ContactDetails>,
}

#[derive(Debug, Clone, Default)]
pub struct ContactDetails {
    /// Absent for a new contact: the service mints one.
    pub id: Option<ContactId>,
    pub name: String,
    pub title: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CreateClient {
    pub details: ClientDetails,
}

#[derive(Debug, Clone)]
pub struct UpdateClient {
    pub client_id: ClientId,
    pub details: ClientDetails,
}
