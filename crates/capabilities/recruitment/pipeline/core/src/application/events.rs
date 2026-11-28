use super::{PendingEvent, Version};
use crate::domain::{Application, ApplicationEvent};
use pipeline_api::events::v1::{self, ApplicationTopic};

/// Where the domain's events meet the published contract.
pub(crate) fn pending(
    application: &Application,
    version: Version,
    event: ApplicationEvent,
) -> PendingEvent {
    let event = match event {
        ApplicationEvent::Created => v1::ApplicationEvent::Created,
        ApplicationEvent::Renamed => v1::ApplicationEvent::StageChanged,
    };
    PendingEvent::on::<ApplicationTopic>(version, &state(application), event)
}

fn state(application: &Application) -> v1::Application {
    v1::Application {
        id: application.id().as_uuid(),
        candidate_id: application.id().as_uuid(),
        job_id: application.id().as_uuid(),
        stage: String::new(),
        previous_stage: None,
        salary: None,
    }
}
