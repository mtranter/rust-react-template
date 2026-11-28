use uuid::Uuid;

app_domain::uuid_newtype!(PlacementId);

impl PlacementId {
    #[allow(clippy::new_without_default)] // a random `default()` would be misleading
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}
