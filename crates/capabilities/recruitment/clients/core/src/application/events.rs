use super::{PendingEvent, Version};
use crate::domain::{Client, ClientEvent};
use clients_api::events::v1::{self, ClientTopic};

/// Where the domain's events meet the published contract.
pub(crate) fn pending(client: &Client, version: Version, event: ClientEvent) -> PendingEvent {
    let event = match event {
        ClientEvent::Created => v1::ClientEvent::Created,
        ClientEvent::Updated => v1::ClientEvent::Updated,
    };
    PendingEvent::on::<ClientTopic>(version, &state(client), event)
}

fn state(client: &Client) -> v1::Client {
    v1::Client {
        id: client.id().as_uuid(),
        name: client.name().to_string(),
        industry: client.industry().map(str::to_string),
        fee_basis_points: client.fee_basis_points(),
        status: client.status().as_str().to_string(),
        owner: client.owner().map(str::to_string),
        contacts: client
            .contacts()
            .iter()
            .map(|c| v1::Contact {
                id: c.id().as_uuid(),
                name: c.name().to_string(),
                title: c.title().map(str::to_string),
            })
            .collect(),
    }
}
