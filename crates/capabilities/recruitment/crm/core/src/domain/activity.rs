use super::subject::{long_text, text};
use super::{ActivityId, CrmError, Subject};
use chrono::{DateTime, Utc};

const MAX_SUMMARY: usize = 200;
const MAX_BODY: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    Call,
    Email,
    Meeting,
    Note,
}

impl ActivityKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::Email => "email",
            Self::Meeting => "meeting",
            Self::Note => "note",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "call" => Some(Self::Call),
            "email" => Some(Self::Email),
            "meeting" => Some(Self::Meeting),
            "note" => Some(Self::Note),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActivityDetails {
    pub kind: ActivityKind,
    pub summary: String,
    pub body: String,
    pub occurred_at: DateTime<Utc>,
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityEvent {
    Logged,
    Edited,
    Deleted,
}

/// A touchpoint logged against a candidate, client or contact. Its subject
/// and who logged it are fixed; what happened may be corrected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    id: ActivityId,
    subject: Subject,
    kind: ActivityKind,
    summary: String,
    body: String,
    occurred_at: DateTime<Utc>,
    logged_by: String,
    created_at: DateTime<Utc>,
}

impl Activity {
    pub fn log(
        id: ActivityId,
        subject: Subject,
        details: ActivityDetails,
        logged_by: String,
        now: DateTime<Utc>,
    ) -> Result<(Self, ActivityEvent), CrmError> {
        let mut activity = Self {
            id,
            subject,
            kind: details.kind,
            summary: String::new(),
            body: String::new(),
            occurred_at: details.occurred_at,
            logged_by,
            created_at: now,
        };
        activity.apply(details)?;
        Ok((activity, ActivityEvent::Logged))
    }

    /// On error the activity is left unchanged.
    pub fn edit(&mut self, details: ActivityDetails) -> Result<ActivityEvent, CrmError> {
        let mut next = self.clone();
        next.apply(details)?;
        *self = next;
        Ok(ActivityEvent::Edited)
    }

    pub fn delete(&self) -> ActivityEvent {
        ActivityEvent::Deleted
    }

    fn apply(&mut self, details: ActivityDetails) -> Result<(), CrmError> {
        self.summary = text("summary", &details.summary, MAX_SUMMARY)?;
        self.body = long_text("body", &details.body, MAX_BODY)?;
        self.kind = details.kind;
        self.occurred_at = details.occurred_at;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: ActivityId,
        subject: Subject,
        kind: ActivityKind,
        summary: String,
        body: String,
        occurred_at: DateTime<Utc>,
        logged_by: String,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            subject,
            kind,
            summary,
            body,
            occurred_at,
            logged_by,
            created_at,
        }
    }

    pub fn id(&self) -> ActivityId {
        self.id
    }
    pub fn subject(&self) -> Subject {
        self.subject
    }
    pub fn kind(&self) -> ActivityKind {
        self.kind
    }
    pub fn summary(&self) -> &str {
        &self.summary
    }
    pub fn body(&self) -> &str {
        &self.body
    }
    pub fn occurred_at(&self) -> DateTime<Utc> {
        self.occurred_at
    }
    pub fn logged_by(&self) -> &str {
        &self.logged_by
    }
    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::SubjectKind;
    use uuid::Uuid;

    fn details(summary: &str) -> ActivityDetails {
        ActivityDetails {
            kind: ActivityKind::Call,
            summary: summary.into(),
            body: String::new(),
            occurred_at: Utc::now(),
        }
    }

    fn subject() -> Subject {
        Subject::new(SubjectKind::Candidate, Uuid::new_v4(), None).unwrap()
    }

    #[test]
    fn an_activity_needs_a_summary() {
        let logged = Activity::log(
            ActivityId::new(),
            subject(),
            details("  "),
            "a".into(),
            Utc::now(),
        );
        assert_eq!(logged.err(), Some(CrmError::Empty { field: "summary" }));
    }

    #[test]
    fn a_rejected_edit_leaves_it_unchanged() {
        let (mut activity, event) = Activity::log(
            ActivityId::new(),
            subject(),
            details(" Intro call "),
            "a".into(),
            Utc::now(),
        )
        .unwrap();
        assert_eq!(event, ActivityEvent::Logged);
        assert_eq!(activity.summary(), "Intro call");
        let before = activity.clone();
        assert!(activity.edit(details("")).is_err());
        assert_eq!(activity, before);
    }

    #[test]
    fn a_contact_needs_its_client() {
        assert_eq!(
            Subject::new(SubjectKind::Contact, Uuid::new_v4(), None),
            Err(CrmError::ContactWithoutClient)
        );
    }
}
