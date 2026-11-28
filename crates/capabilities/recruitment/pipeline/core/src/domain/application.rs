use super::{
    ApplicationError, ApplicationEvent, ApplicationId, CreateApplication, RenameApplication,
};
use chrono::{DateTime, Utc};

const MAX_NAME_LEN: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    id: ApplicationId,
    name: String,
    created_at: DateTime<Utc>,
}

impl Application {
    pub fn create(
        id: ApplicationId,
        cmd: CreateApplication,
        now: DateTime<Utc>,
    ) -> Result<(Self, ApplicationEvent), ApplicationError> {
        let application = Self {
            id,
            name: name(&cmd.name)?,
            created_at: now,
        };
        Ok((application, ApplicationEvent::Created))
    }

    /// On error the application is left unchanged.
    pub fn rename(&mut self, cmd: RenameApplication) -> Result<ApplicationEvent, ApplicationError> {
        self.name = name(&cmd.name)?;
        Ok(ApplicationEvent::Renamed)
    }

    /// Skips invariants: for repositories rebuilding persisted state only.
    pub fn restore(id: ApplicationId, name: String, created_at: DateTime<Utc>) -> Self {
        Self {
            id,
            name,
            created_at,
        }
    }

    pub fn id(&self) -> ApplicationId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

fn name(raw: &str) -> Result<String, ApplicationError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ApplicationError::EmptyName);
    }
    if name.len() > MAX_NAME_LEN {
        return Err(ApplicationError::NameTooLong { max: MAX_NAME_LEN });
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(name: &str) -> Result<Application, ApplicationError> {
        Application::create(
            ApplicationId::new(),
            CreateApplication { name: name.into() },
            Utc::now(),
        )
        .map(|(application, _)| application)
    }

    #[test]
    fn create_trims_and_bounds_the_name() {
        assert_eq!(create("  First ").unwrap().name(), "First");
        assert_eq!(create("   "), Err(ApplicationError::EmptyName));
        assert_eq!(
            create(&"x".repeat(MAX_NAME_LEN + 1)),
            Err(ApplicationError::NameTooLong { max: MAX_NAME_LEN })
        );
    }

    #[test]
    fn each_transition_says_what_happened() {
        let (mut application, created) = Application::create(
            ApplicationId::new(),
            CreateApplication {
                name: "First".into(),
            },
            Utc::now(),
        )
        .unwrap();
        let renamed = application.rename(RenameApplication {
            application_id: application.id(),
            name: "Second".into(),
        });
        assert_eq!(created, ApplicationEvent::Created);
        assert_eq!(renamed, Ok(ApplicationEvent::Renamed));
    }

    #[test]
    fn a_rejected_rename_leaves_the_application_unchanged() {
        let mut application = create("First").unwrap();
        let before = application.clone();
        let result = application.rename(RenameApplication {
            application_id: application.id(),
            name: "".into(),
        });
        assert_eq!(result, Err(ApplicationError::EmptyName));
        assert_eq!(application, before);
    }
}
