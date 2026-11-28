use super::Job;
use app_authz::{Resource, Value};

/// What can be done to a job, as its policies and grants name it (ADR 0040).
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum JobAction {
    Create,
    View,
    Update,
    List,
}

impl Resource for Job {
    const KIND: &'static str = "job";
    /// What a condition in its policy may name: add an attribute here and in
    /// `attr` before a scope or rule uses it.
    const ATTRS: &'static [&'static str] = &["id", "clientId", "status"];
    type Action = JobAction;
    const VIEW: Option<JobAction> = Some(JobAction::View);

    fn attr(&self, name: &str) -> Option<Value> {
        match name {
            "id" => Some(self.id().to_string().into()),
            "clientId" => Some(self.client_id().to_string().into()),
            "status" => Some(self.status().as_str().into()),
            _ => None,
        }
    }
}
