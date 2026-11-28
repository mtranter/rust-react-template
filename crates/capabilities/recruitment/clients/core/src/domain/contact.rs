use super::ContactId;

/// Someone at the client a recruiter deals with: a child of its client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    id: ContactId,
    name: String,
    title: Option<String>,
    email: Option<String>,
    phone: Option<String>,
}

impl Contact {
    pub fn restore(
        id: ContactId,
        name: String,
        title: Option<String>,
        email: Option<String>,
        phone: Option<String>,
    ) -> Self {
        Self {
            id,
            name,
            title,
            email,
            phone,
        }
    }

    pub fn id(&self) -> ContactId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    pub fn phone(&self) -> Option<&str> {
        self.phone.as_deref()
    }
}
