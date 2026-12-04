use app_authz::{Resource, Value};

/// The action bar itself, as its policies and grants name it (ADR 0040). What each entry
/// shows is decided by its own Module's resource, not by this one.
pub struct Search;

#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum SearchAction {
    Search,
}

impl Resource for Search {
    const KIND: &'static str = "search";
    const ATTRS: &'static [&'static str] = &[];
    type Action = SearchAction;

    fn attr(&self, _name: &str) -> Option<Value> {
        None
    }
}
