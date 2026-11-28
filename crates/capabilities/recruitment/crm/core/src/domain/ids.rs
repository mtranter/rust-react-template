use uuid::Uuid;

app_domain::uuid_newtype!(ActivityId);
app_domain::uuid_newtype!(TaskId);
app_domain::uuid_newtype!(LeadId);

#[allow(clippy::new_without_default)] // a random `default()` would be misleading
impl ActivityId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

#[allow(clippy::new_without_default)]
impl TaskId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

#[allow(clippy::new_without_default)]
impl LeadId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}
