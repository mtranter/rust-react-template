//! What `clients` announces (ADR 0012): one topic per aggregate root, each event
//! carrying the root as it now is.

pub mod v1 {
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    /// What every clients event carries: the hiring company as it now is, its
    /// contacts' names and roles included (not their email or phone). Only
    /// gains fields, each `#[serde(default)]`.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Client {
        pub id: Uuid,
        pub name: String,
        #[serde(default)]
        pub industry: Option<String>,
        /// The agreed fee on a placement, in basis points of first-year salary
        /// (2000 is 20%).
        #[serde(default)]
        pub fee_basis_points: u32,
        /// `prospect`, `active` or `dormant`.
        #[serde(default)]
        pub status: String,
        /// The owning recruiter's token subject.
        #[serde(default)]
        pub owner: Option<String>,
        /// In the client's order. A contact keeps its id across updates.
        #[serde(default)]
        pub contacts: Vec<Contact>,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Contact {
        pub id: Uuid,
        pub name: String,
        #[serde(default)]
        pub title: Option<String>,
    }

    app_events::topic! {
        /// Everything that happens to a client, keyed by its id.
        pub topic ClientTopic("clients.client.v1") {
            source: "/clients",
            retention: app_events::TimeDelta::days(7),
            entity: Client,
            key: |client| client.id.to_string(),
            events: ClientEvent, ClientEventKind;
            ClientCreated => Created: "clients.client_created",
            ClientUpdated => Updated: "clients.client_updated",
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_event_round_trips() {
            let events = [ClientEvent::Created, ClientEvent::Updated];
            for event in &events {
                let (event_type, context) = event.encode().unwrap();
                assert_eq!(&ClientEvent::decode(event_type, context).unwrap(), event);
            }
            assert_eq!(events.len(), ClientEventKind::ALL.len());
        }
    }
}
