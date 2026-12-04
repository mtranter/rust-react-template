//! How a Module puts its roots in the action bar (ADR 0058): a [`SearchMapper`]
//! in its `-api`, a pure function from a Topic's entity to a [`SearchEntry`],
//! which the `search` Module projects. The first per-Module mapper; ADR 0057's
//! `GraphMapper` sits beside it.

use app_events::Topic;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// One record worth jumping to: a few words, never long text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchEntry {
    /// What kind of record it is, as people call it ("Notes"): results are grouped by it.
    pub concept: &'static str,
    pub title: String,
    pub subtitle: Option<String>,
    /// Other words that should find it, never shown.
    pub keywords: Vec<String>,
    /// Other entries whose titles also find this one, kept current as they change:
    /// a note's author, so typing their name finds the note.
    pub related: Vec<Uuid>,
    pub scope: SearchScope,
    /// The id of the Capability whose App shows it (ADR 0047).
    pub app: &'static str,
    /// Where in the SPA Enter goes.
    pub route: String,
    pub updated_at: DateTime<Utc>,
}

/// Who may see the entry: whoever may perform `action` on `resource` with these
/// attributes, as the owning Module's policies decide for its own screen (ADR 0040).
/// Each attribute is as the resource's `Resource::attr` answers it, written as text
/// (`true`, `42`, a lowercase hyphenated uuid), `None` for its null.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchScope {
    pub resource: &'static str,
    pub action: &'static str,
    pub attrs: Vec<(&'static str, Option<String>)>,
}

/// A Module's choice of what of `Topic` appears in search. Pure: the same
/// entity always maps to the same entry.
pub trait SearchMapper: Send + Sync + 'static {
    type Topic: Topic;
    /// The resource and action its entries' scopes name, so a caller's plan is
    /// known before any row is read.
    const RESOURCE: &'static str;
    const ACTION: &'static str;

    /// `None` when the root shouldn't be found (yet, or any more): its entry is removed.
    /// `time` is when the event was recorded, for an entity that says nothing newer.
    fn entry(entity: &<Self::Topic as Topic>::Entity, time: DateTime<Utc>) -> Option<SearchEntry>;

    /// Whether the event ends the root, so its entry is removed.
    fn removes(event: &<Self::Topic as Topic>::Event) -> bool;
}
