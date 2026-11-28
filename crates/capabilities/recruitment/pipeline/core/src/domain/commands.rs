use super::ApplicationId;

#[derive(Debug, Clone)]
pub struct CreateApplication {
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct RenameApplication {
    pub application_id: ApplicationId,
    pub name: String,
}
