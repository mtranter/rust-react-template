//! What `crm` announces (ADR 0012): one topic per aggregate root, each event
//! carrying the root as it now is.

pub mod v1 {
    use chrono::{DateTime, NaiveDate, Utc};
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    /// What a CRM record is about. `kind` is `candidate`, `client` or
    /// `contact`; `id` is that module's id (a contact's is its own, with its
    /// client's in `clientId`).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Subject {
        pub kind: String,
        pub id: Uuid,
        #[serde(default)]
        pub client_id: Option<Uuid>,
    }

    /// A logged touchpoint. `kind` is `call`, `email`, `meeting` or `note`.
    /// The body is left out: it is the recruiter's own words.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Activity {
        pub id: Uuid,
        pub subject: Subject,
        pub kind: String,
        pub summary: String,
        pub occurred_at: DateTime<Utc>,
        /// The recruiter's token subject who logged it.
        pub logged_by: String,
    }

    app_events::topic! {
        /// Every activity logged, keyed by its id.
        pub topic ActivityTopic("crm.activity.v1") {
            source: "/crm/activities",
            retention: app_events::TimeDelta::days(7),
            entity: Activity,
            key: |activity| activity.id.to_string(),
            events: ActivityEvent, ActivityEventKind;
            ActivityLogged => Logged: "crm.activity_logged",
            ActivityEdited => Edited: "crm.activity_edited",
            ActivityDeleted => Deleted: "crm.activity_deleted",
        }
    }

    /// A follow-up task for a recruiter.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Task {
        pub id: Uuid,
        pub title: String,
        pub due_on: NaiveDate,
        /// The owning recruiter's token subject.
        pub owner: String,
        #[serde(default)]
        pub subject: Option<Subject>,
        pub done: bool,
    }

    app_events::topic! {
        /// Everything that happens to a follow-up task, keyed by its id.
        /// `TaskDue` is announced once, when its due date starts (UTC) and it is
        /// still open.
        pub topic TaskTopic("crm.task.v1") {
            source: "/crm/tasks",
            retention: app_events::TimeDelta::days(7),
            entity: Task,
            key: |task| task.id.to_string(),
            events: TaskEvent, TaskEventKind;
            TaskCreated => Created: "crm.task_created",
            TaskEdited => Edited: "crm.task_edited",
            TaskCompleted => Completed: "crm.task_completed",
            TaskReopened => Reopened: "crm.task_reopened",
            TaskDue => Due: "crm.task_due",
        }
    }

    /// A business-development opportunity with a prospect company. `stage`
    /// is `prospect`, `contacted`, `meeting`, `proposal`, `won` or `lost`.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Lead {
        pub id: Uuid,
        pub company: String,
        #[serde(default)]
        pub contact_name: Option<String>,
        pub stage: String,
        /// Estimated fee, whole currency units.
        #[serde(default)]
        pub estimated_value: Option<i64>,
        pub owner: String,
        /// The `clients` client it became, once won and converted.
        #[serde(default)]
        pub client_id: Option<Uuid>,
    }

    app_events::topic! {
        /// Everything that happens to a lead, keyed by its id.
        pub topic LeadTopic("crm.lead.v1") {
            source: "/crm/leads",
            retention: app_events::TimeDelta::days(7),
            entity: Lead,
            key: |lead| lead.id.to_string(),
            events: LeadEvent, LeadEventKind;
            LeadOpened => Opened: "crm.lead_opened",
            LeadEdited => Edited: "crm.lead_edited",
            LeadStageChanged => StageChanged: "crm.lead_stage_changed",
            LeadWon => Won: "crm.lead_won",
            LeadLost => Lost: "crm.lead_lost",
            LeadConverted => Converted: "crm.lead_converted",
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_event_round_trips() {
            let events = [
                ActivityEvent::Logged,
                ActivityEvent::Edited,
                ActivityEvent::Deleted,
            ];
            for event in &events {
                let (t, c) = event.encode().unwrap();
                assert_eq!(&ActivityEvent::decode(t, c).unwrap(), event);
            }
            assert_eq!(events.len(), ActivityEventKind::ALL.len());
            let events = [
                TaskEvent::Created,
                TaskEvent::Edited,
                TaskEvent::Completed,
                TaskEvent::Reopened,
                TaskEvent::Due,
            ];
            for event in &events {
                let (t, c) = event.encode().unwrap();
                assert_eq!(&TaskEvent::decode(t, c).unwrap(), event);
            }
            assert_eq!(events.len(), TaskEventKind::ALL.len());
            let events = [
                LeadEvent::Opened,
                LeadEvent::Edited,
                LeadEvent::StageChanged,
                LeadEvent::Won,
                LeadEvent::Lost,
                LeadEvent::Converted,
            ];
            for event in &events {
                let (t, c) = event.encode().unwrap();
                assert_eq!(&LeadEvent::decode(t, c).unwrap(), event);
            }
            assert_eq!(events.len(), LeadEventKind::ALL.len());
        }
    }
}
