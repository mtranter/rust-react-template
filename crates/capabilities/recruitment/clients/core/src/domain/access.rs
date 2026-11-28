use super::Client;
use app_authz::{Resource, Value};

/// What can be done to a client, as its policies and grants name it (ADR 0040).
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum ClientAction {
    Create,
    View,
    Update,
    List,
    Search,
}

impl Resource for Client {
    const KIND: &'static str = "client";
    /// What a condition in its policy may name: add an attribute here and in
    /// `attr` before a scope or rule uses it.
    const ATTRS: &'static [&'static str] = &["id", "owner"];
    type Action = ClientAction;
    const VIEW: Option<ClientAction> = Some(ClientAction::View);

    fn attr(&self, name: &str) -> Option<Value> {
        match name {
            "id" => Some(self.id().to_string().into()),
            "owner" => Some(self.owner().unwrap_or_default().to_string().into()),
            _ => None,
        }
    }
}
