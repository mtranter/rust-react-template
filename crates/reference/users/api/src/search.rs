//! How a user appears in the action bar (ADR 0058).

use crate::events::v1::{User, UserEvent, UserTopic};
use app_events::{SearchEntry, SearchMapper, SearchScope};
use chrono::{DateTime, Utc};

pub struct UserSearch;

impl SearchMapper for UserSearch {
    type Topic = UserTopic;
    const RESOURCE: &'static str = "user";
    const ACTION: &'static str = "view";

    fn entry(user: &User, time: DateTime<Utc>) -> Option<SearchEntry> {
        Some(SearchEntry {
            concept: "People",
            title: user.display_name.clone(),
            subtitle: Some(user.email.clone()),
            keywords: vec![user.email.clone()],
            related: Vec::new(),
            scope: SearchScope {
                resource: Self::RESOURCE,
                action: Self::ACTION,
                attrs: vec![("id", Some(user.id.to_string()))],
            },
            // Users have no screen of their own: their notes are where they show.
            app: "notes",
            route: format!("/notes/search?q={}", encode(&user.display_name)),
            updated_at: time,
        })
    }

    fn removes(event: &UserEvent) -> bool {
        matches!(event, UserEvent::Deleted)
    }
}

/// Percent-encodes all but RFC 3986's unreserved characters.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn a_user_is_found_by_name_or_email_and_lands_on_their_notes() {
        let user = User {
            id: Uuid::from_u128(7),
            email: "ada@example.com".into(),
            display_name: "Ada Lovelace".into(),
        };
        let entry = UserSearch::entry(&user, DateTime::from_timestamp(0, 0).unwrap()).unwrap();
        assert_eq!(entry.title, "Ada Lovelace");
        assert_eq!(entry.subtitle.as_deref(), Some("ada@example.com"));
        assert_eq!(entry.keywords, ["ada@example.com"]);
        assert_eq!(entry.route, "/notes/search?q=Ada%20Lovelace");
        assert_eq!(
            entry.scope.attrs,
            [("id", Some(Uuid::from_u128(7).to_string()))]
        );
    }

    #[test]
    fn only_deleting_removes_them() {
        assert!(UserSearch::removes(&UserEvent::Deleted));
        assert!(!UserSearch::removes(&UserEvent::DisplayNameChanged));
    }
}
