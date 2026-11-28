use super::{PendingEvent, Version};
use crate::domain::{Activity, ActivityEvent, Lead, LeadEvent, Subject, Task, TaskEvent};
use crm_api::events::v1::{self, ActivityTopic, LeadTopic, TaskTopic};

fn subject(subject: Subject) -> v1::Subject {
    v1::Subject {
        kind: subject.kind().as_str().into(),
        id: subject.id(),
        client_id: subject.client_id(),
    }
}

pub(crate) fn activity_pending(
    activity: &Activity,
    version: Version,
    event: ActivityEvent,
) -> PendingEvent {
    let event = match event {
        ActivityEvent::Logged => v1::ActivityEvent::Logged,
        ActivityEvent::Edited => v1::ActivityEvent::Edited,
        ActivityEvent::Deleted => v1::ActivityEvent::Deleted,
    };
    PendingEvent::on::<ActivityTopic>(version, &activity_state(activity), event)
}

pub(crate) fn activity_state(activity: &Activity) -> v1::Activity {
    v1::Activity {
        id: activity.id().as_uuid(),
        subject: subject(activity.subject()),
        kind: activity.kind().as_str().into(),
        summary: activity.summary().into(),
        occurred_at: activity.occurred_at(),
        logged_by: activity.logged_by().into(),
    }
}

pub(crate) fn task_pending(task: &Task, version: Version, event: TaskEvent) -> PendingEvent {
    let event = match event {
        TaskEvent::Created => v1::TaskEvent::Created,
        TaskEvent::Edited => v1::TaskEvent::Edited,
        TaskEvent::Completed => v1::TaskEvent::Completed,
        TaskEvent::Reopened => v1::TaskEvent::Reopened,
        TaskEvent::Due => v1::TaskEvent::Due,
    };
    PendingEvent::on::<TaskTopic>(version, &task_state(task), event)
}

pub(crate) fn task_state(task: &Task) -> v1::Task {
    v1::Task {
        id: task.id().as_uuid(),
        title: task.title().into(),
        due_on: task.due_on(),
        owner: task.owner().into(),
        subject: task.subject().map(subject),
        done: task.is_done(),
    }
}

pub(crate) fn lead_pending(lead: &Lead, version: Version, event: LeadEvent) -> PendingEvent {
    let event = match event {
        LeadEvent::Opened => v1::LeadEvent::Opened,
        LeadEvent::Edited => v1::LeadEvent::Edited,
        LeadEvent::StageChanged => v1::LeadEvent::StageChanged,
        LeadEvent::Won => v1::LeadEvent::Won,
        LeadEvent::Lost => v1::LeadEvent::Lost,
        LeadEvent::Converted => v1::LeadEvent::Converted,
    };
    PendingEvent::on::<LeadTopic>(version, &lead_state(lead), event)
}

pub(crate) fn lead_state(lead: &Lead) -> v1::Lead {
    v1::Lead {
        id: lead.id().as_uuid(),
        company: lead.company().into(),
        contact_name: lead.contact_name().map(Into::into),
        stage: lead.stage().as_str().into(),
        estimated_value: lead.estimated_value(),
        owner: lead.owner().into(),
        client_id: lead.client_id(),
    }
}
