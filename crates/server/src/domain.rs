//! `describe_domain` (ADR 0056): the Domain Graph `make graph` checks in, embedded so the
//! binary serves the graph it was built with.

use app_web::{ApiResult, Caller};
use poem_openapi::{OpenApi, Tags, payload::Json};
use serde_json::Value;

const GRAPH: &str = include_str!("../../../docs/domain-graph.json");

#[derive(Tags)]
enum ApiTag {
    Domain,
}

#[derive(Default)]
pub struct DomainEndpoints;

#[OpenApi(prefix_path = "/domain", tag = "ApiTag::Domain")]
impl DomainEndpoints {
    /// Describe the app's domain before acting in it: every Concept (a kind of record, such
    /// as a note or a role) by `<capability>/<Concept>`, the Module owning it, what it means,
    /// the Topic and event types announcing its changes, and the operations (tool names) that
    /// read or change it; and every Relation between Concepts, with the field holding the
    /// target's id, its cardinality and its inverse. Any signed-in caller may read it.
    #[oai(path = "/", method = "get", operation_id = "describe_domain")]
    async fn describe(&self, _caller: Caller) -> ApiResult<Json<Value>> {
        Ok(Json(
            serde_json::from_str(GRAPH).expect("docs/domain-graph.json is JSON"),
        ))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_served_graph_is_the_checked_in_one() {
        let graph: serde_json::Value = serde_json::from_str(super::GRAPH).unwrap();
        assert!(graph["concepts"].as_array().is_some_and(|c| !c.is_empty()));
    }
}
