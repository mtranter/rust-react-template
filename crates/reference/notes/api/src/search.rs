//! How a note appears in the action bar (ADR 0058).

use crate::events::v1::{Note, NoteEvent, NoteTopic};
use app_search::{SearchEntry, SearchMapper, SearchScope};
use chrono::{DateTime, Utc};

pub struct NoteSearch;

impl SearchMapper for NoteSearch {
    type Topic = NoteTopic;
    const RESOURCE: &'static str = "note";
    const ACTION: &'static str = "view";

    fn entry(note: &Note, time: DateTime<Utc>) -> Option<SearchEntry> {
        Some(SearchEntry {
            concept: "Notes",
            title: note.title.clone(),
            subtitle: note.archived_at.map(|_| "Archived".to_owned()),
            keywords: note.items.iter().map(|i| i.text.clone()).collect(),
            related: vec![note.author_id],
            scope: SearchScope {
                resource: Self::RESOURCE,
                action: Self::ACTION,
                attrs: vec![
                    ("authorId", Some(note.author_id.to_string())),
                    ("archived", Some(note.archived_at.is_some().to_string())),
                ],
            },
            app: "notes",
            route: format!("/notes?note={}", note.id),
            updated_at: time,
        })
    }

    fn removes(event: &NoteEvent) -> bool {
        matches!(event, NoteEvent::Deleted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::v1::Item;
    use uuid::Uuid;

    fn note() -> Note {
        Note {
            id: Uuid::from_u128(1),
            author_id: Uuid::from_u128(2),
            title: "Standup minutes".into(),
            body: "Long text that is never indexed".into(),
            archived_at: None,
            items: vec![Item {
                id: Uuid::from_u128(3),
                text: "agenda".into(),
            }],
            created_at: None,
        }
    }

    #[test]
    fn a_note_is_found_by_its_title_items_and_author_and_seen_as_its_screen_sees_it() {
        let time = DateTime::from_timestamp(0, 0).unwrap();
        let entry = NoteSearch::entry(&note(), time).unwrap();
        assert_eq!(entry.title, "Standup minutes");
        assert_eq!(entry.keywords, ["agenda"]);
        assert_eq!(entry.related, [Uuid::from_u128(2)]);
        assert_eq!(entry.subtitle, None);
        assert_eq!(entry.route, format!("/notes?note={}", Uuid::from_u128(1)));
        assert_eq!(
            entry.scope.attrs,
            [
                ("authorId", Some(Uuid::from_u128(2).to_string())),
                ("archived", Some("false".into())),
            ]
        );
        assert!(!entry.keywords.iter().any(|k| k.contains("Long text")));
    }

    #[test]
    fn an_archived_note_says_so() {
        let mut archived = note();
        archived.archived_at = DateTime::from_timestamp(1, 0);
        let entry = NoteSearch::entry(&archived, archived.archived_at.unwrap()).unwrap();
        assert_eq!(entry.subtitle.as_deref(), Some("Archived"));
        assert_eq!(entry.scope.attrs[1], ("archived", Some("true".into())));
    }

    #[test]
    fn only_deleting_removes_it() {
        assert!(NoteSearch::removes(&NoteEvent::Deleted));
        assert!(!NoteSearch::removes(&NoteEvent::Archived));
    }
}
