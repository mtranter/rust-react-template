use super::Placement;
use app_authz::{Resource, Value};

/// What can be done to a placement, as its policies and grants name it (ADR 0040).
/// `Make` is the worker's, as `System`, on a placed application: no operation makes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum PlacementAction {
    Make,
    View,
    Update,
    List,
    Report,
}

impl Resource for Placement {
    const KIND: &'static str = "placement";
    /// What a condition in its policy may name: add an attribute here and in
    /// `attr` before a scope or rule uses it.
    const ATTRS: &'static [&'static str] = &["id", "clientId", "status"];
    type Action = PlacementAction;
    const VIEW: Option<PlacementAction> = Some(PlacementAction::View);

    fn attr(&self, name: &str) -> Option<Value> {
        match name {
            "id" => Some(self.id().to_string().into()),
            "clientId" => Some(self.terms().client_id.to_string().into()),
            "status" => Some(self.status().as_str().into()),
            _ => None,
        }
    }
}
