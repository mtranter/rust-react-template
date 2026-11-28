use super::{PendingEvent, Version};
use crate::domain::{Application, ApplicationEvent};
use pipeline_api::events::v1::{self, ApplicationTopic};

/// Where the domain's events meet the published contract.
pub(crate) fn pending(
    application: &Application,
    version: Version,
    event: ApplicationEvent,
) -> PendingEvent {
    let (event, previous_stage) = match event {
        ApplicationEvent::Created => (v1::ApplicationEvent::Created, None),
        ApplicationEvent::StageChanged { from } => (
            v1::ApplicationEvent::StageChanged,
            Some(from.as_str().to_string()),
        ),
    };
    PendingEvent::on::<ApplicationTopic>(version, &state(application, previous_stage), event)
}

fn state(application: &Application, previous_stage: Option<String>) -> v1::Application {
    v1::Application {
        id: application.id().as_uuid(),
        candidate_id: application.candidate_id(),
        job_id: application.job_id(),
        stage: application.stage().as_str().to_string(),
        previous_stage,
        salary: application.salary(),
    }
}
