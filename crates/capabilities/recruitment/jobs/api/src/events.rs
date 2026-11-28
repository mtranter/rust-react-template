//! What `jobs` announces (ADR 0012): one topic per aggregate root, each event
//! carrying the root as it now is.

pub mod v1 {
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    /// What every jobs event carries: the requisition as it now is, but its
    /// description and audit fields. Only gains fields, each `#[serde(default)]`.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Job {
        pub id: Uuid,
        /// The hiring client (`clients.client.v1`'s key).
        pub client_id: Uuid,
        pub title: String,
        #[serde(default)]
        pub required_skills: Vec<String>,
        /// Yearly, in whole currency units.
        #[serde(default)]
        pub salary_min: Option<i64>,
        #[serde(default)]
        pub salary_max: Option<i64>,
        #[serde(default)]
        pub location: String,
        /// `onsite`, `hybrid` or `remote`.
        #[serde(default)]
        pub workplace: String,
        /// `open`, `on_hold`, `filled` or `closed`.
        #[serde(default)]
        pub status: String,
    }

    app_events::topic! {
        /// Everything that happens to a job, keyed by its id.
        pub topic JobTopic("jobs.job.v1") {
            source: "/jobs",
            retention: app_events::TimeDelta::days(7),
            entity: Job,
            key: |job| job.id.to_string(),
            events: JobEvent, JobEventKind;
            JobOpened => Opened: "jobs.job_opened",
            JobUpdated => Updated: "jobs.job_updated",
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_event_round_trips() {
            let events = [JobEvent::Opened, JobEvent::Updated];
            for event in &events {
                let (event_type, context) = event.encode().unwrap();
                assert_eq!(&JobEvent::decode(event_type, context).unwrap(), event);
            }
            assert_eq!(events.len(), JobEventKind::ALL.len());
        }
    }
}
