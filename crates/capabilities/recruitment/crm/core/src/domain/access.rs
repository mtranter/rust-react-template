use super::{Activity, Lead, Task};
use app_authz::{Resource, Value};

/// What can be done to an activity (ADR 0040).
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum ActivityAction {
    Log,
    View,
    Edit,
    Delete,
    List,
}

impl Resource for Activity {
    const KIND: &'static str = "activity";
    const ATTRS: &'static [&'static str] = &["id", "loggedBy"];
    type Action = ActivityAction;
    const VIEW: Option<ActivityAction> = Some(ActivityAction::View);

    fn attr(&self, name: &str) -> Option<Value> {
        match name {
            "id" => Some(self.id().to_string().into()),
            "loggedBy" => Some(self.logged_by().to_string().into()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum TaskAction {
    Create,
    View,
    Edit,
    Complete,
    List,
}

impl Resource for Task {
    const KIND: &'static str = "task";
    const ATTRS: &'static [&'static str] = &["id", "owner"];
    type Action = TaskAction;
    const VIEW: Option<TaskAction> = Some(TaskAction::View);

    fn attr(&self, name: &str) -> Option<Value> {
        match name {
            "id" => Some(self.id().to_string().into()),
            "owner" => Some(self.owner().to_string().into()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum LeadAction {
    Open,
    View,
    Edit,
    Move,
    Convert,
    List,
}

impl Resource for Lead {
    const KIND: &'static str = "lead";
    const ATTRS: &'static [&'static str] = &["id", "owner"];
    type Action = LeadAction;
    const VIEW: Option<LeadAction> = Some(LeadAction::View);

    fn attr(&self, name: &str) -> Option<Value> {
        match name {
            "id" => Some(self.id().to_string().into()),
            "owner" => Some(self.owner().to_string().into()),
            _ => None,
        }
    }
}
