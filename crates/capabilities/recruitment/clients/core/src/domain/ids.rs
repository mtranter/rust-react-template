use uuid::Uuid;

app_domain::uuid_newtype!(ClientId);
app_domain::uuid_newtype!(ContactId);

impl ClientId {
    #[allow(clippy::new_without_default)] // a random `default()` would be misleading
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl ContactId {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}
