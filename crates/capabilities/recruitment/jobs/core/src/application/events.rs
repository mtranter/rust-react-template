use super::{PendingEvent, Version};
use crate::domain::{Job, JobEvent};
use jobs_api::events::v1::{self, JobTopic};

/// Where the domain's events meet the published contract.
pub(crate) fn pending(job: &Job, version: Version, event: JobEvent) -> PendingEvent {
    let event = match event {
        JobEvent::Opened => v1::JobEvent::Opened,
        JobEvent::Updated => v1::JobEvent::Updated,
    };
    PendingEvent::on::<JobTopic>(version, &state(job), event)
}

fn state(job: &Job) -> v1::Job {
    v1::Job {
        id: job.id().as_uuid(),
        client_id: job.client_id(),
        title: job.title().to_string(),
        required_skills: job.required_skills().to_vec(),
        salary_min: job.salary_min(),
        salary_max: job.salary_max(),
        location: job.location().to_string(),
        workplace: job.workplace().as_str().to_string(),
        status: job.status().as_str().to_string(),
    }
}
