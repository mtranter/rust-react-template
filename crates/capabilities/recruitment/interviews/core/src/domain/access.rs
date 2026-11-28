use super::Interview;
use app_authz::{Resource, Value};

/// What can be done to an interview, as its policies and grants name it (ADR 0040).
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum InterviewAction {
    Schedule,
    View,
    Reschedule,
    Cancel,
    RecordOutcome,
    List,
}

impl Resource for Interview {
    const KIND: &'static str = "interview";
    /// What a condition in its policy may name: add an attribute here and in
    /// `attr` before a scope or rule uses it.
    const ATTRS: &'static [&'static str] = &["id", "applicationId", "status"];
    type Action = InterviewAction;
    const VIEW: Option<InterviewAction> = Some(InterviewAction::View);

    fn attr(&self, name: &str) -> Option<Value> {
        match name {
            "id" => Some(self.id().to_string().into()),
            "applicationId" => Some(self.application_id().to_string().into()),
            "status" => Some(self.status().as_str().into()),
            _ => None,
        }
    }
}
