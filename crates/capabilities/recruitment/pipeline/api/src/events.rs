//! What `pipeline` announces (ADR 0012): one topic per aggregate root, each event
//! carrying the root as it now is.

pub mod v1 {
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    /// An application: a candidate put forward for a job, and where it stands.
    /// Only gains fields, each `#[serde(default)]`.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Application {
        pub id: Uuid,
        /// `candidates.candidate.v1`'s key.
        pub candidate_id: Uuid,
        /// `jobs.job.v1`'s key.
        pub job_id: Uuid,
        /// `sourced`, `screened`, `submitted`, `interviewing`, `offer`, `placed`
        /// or `rejected`.
        pub stage: String,
        /// The stage it left, on a `StageChanged`; `None` on `ApplicationCreated`.
        #[serde(default)]
        pub previous_stage: Option<String>,
        /// The offered yearly salary in whole currency units: always set once
        /// the application has reached `offer` or `placed`.
        #[serde(default)]
        pub salary: Option<i64>,
    }

    app_events::topic! {
        /// Everything that happens to an application, keyed by its id.
        pub topic ApplicationTopic("pipeline.application.v1") {
            source: "/pipeline",
            retention: app_events::TimeDelta::days(7),
            entity: Application,
            key: |application| application.id.to_string(),
            events: ApplicationEvent, ApplicationEventKind;
            ApplicationCreated => Created: "pipeline.application_created",
            StageChanged => StageChanged: "pipeline.stage_changed",
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_event_round_trips() {
            let events = [ApplicationEvent::Created, ApplicationEvent::StageChanged];
            for event in &events {
                let (event_type, context) = event.encode().unwrap();
                assert_eq!(
                    &ApplicationEvent::decode(event_type, context).unwrap(),
                    event
                );
            }
            assert_eq!(events.len(), ApplicationEventKind::ALL.len());
        }
    }
}
