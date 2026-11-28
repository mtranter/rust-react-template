use super::subject::{long_text, text};
use super::{CrmError, Subject, TaskId};
use chrono::{DateTime, NaiveDate, Utc};

const MAX_TITLE: usize = 200;
const MAX_NOTES: usize = 5_000;

#[derive(Debug, Clone)]
pub struct TaskDetails {
    pub title: String,
    pub notes: String,
    pub due_on: NaiveDate,
    pub owner: String,
    pub subject: Option<Subject>,
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskEvent {
    Created,
    Edited,
    Completed,
    Reopened,
    Due,
}

/// A recruiter's follow-up, due on a day, optionally about a candidate,
/// client or contact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    id: TaskId,
    title: String,
    notes: String,
    due_on: NaiveDate,
    owner: String,
    subject: Option<Subject>,
    completed_at: Option<DateTime<Utc>>,
    /// The due date `TaskDue` was last announced for, so it is announced once.
    announced_due_on: Option<NaiveDate>,
    created_at: DateTime<Utc>,
}

impl Task {
    pub fn create(
        id: TaskId,
        details: TaskDetails,
        now: DateTime<Utc>,
    ) -> Result<(Self, TaskEvent), CrmError> {
        let mut task = Self {
            id,
            title: String::new(),
            notes: String::new(),
            due_on: details.due_on,
            owner: String::new(),
            subject: None,
            completed_at: None,
            announced_due_on: None,
            created_at: now,
        };
        task.apply(details)?;
        Ok((task, TaskEvent::Created))
    }

    /// On error the task is left unchanged.
    pub fn edit(&mut self, details: TaskDetails) -> Result<TaskEvent, CrmError> {
        let mut next = self.clone();
        next.apply(details)?;
        *self = next;
        Ok(TaskEvent::Edited)
    }

    /// `None` when it is already done.
    pub fn complete(&mut self, now: DateTime<Utc>) -> Option<TaskEvent> {
        if self.completed_at.is_some() {
            return None;
        }
        self.completed_at = Some(now);
        Some(TaskEvent::Completed)
    }

    /// `None` when it is still open.
    pub fn reopen(&mut self) -> Option<TaskEvent> {
        self.completed_at.take().map(|_| TaskEvent::Reopened)
    }

    /// `TaskDue`, once its due date has come, if it is still open and wasn't
    /// already announced for that date.
    pub fn fall_due(&mut self, today: NaiveDate) -> Option<TaskEvent> {
        if self.completed_at.is_some()
            || self.due_on > today
            || self.announced_due_on == Some(self.due_on)
        {
            return None;
        }
        self.announced_due_on = Some(self.due_on);
        Some(TaskEvent::Due)
    }

    fn apply(&mut self, details: TaskDetails) -> Result<(), CrmError> {
        self.title = text("title", &details.title, MAX_TITLE)?;
        self.notes = long_text("notes", &details.notes, MAX_NOTES)?;
        self.owner = text("owner", &details.owner, 200)?;
        self.due_on = details.due_on;
        self.subject = details.subject;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: TaskId,
        title: String,
        notes: String,
        due_on: NaiveDate,
        owner: String,
        subject: Option<Subject>,
        completed_at: Option<DateTime<Utc>>,
        announced_due_on: Option<NaiveDate>,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            title,
            notes,
            due_on,
            owner,
            subject,
            completed_at,
            announced_due_on,
            created_at,
        }
    }

    pub fn id(&self) -> TaskId {
        self.id
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn notes(&self) -> &str {
        &self.notes
    }
    pub fn due_on(&self) -> NaiveDate {
        self.due_on
    }
    pub fn owner(&self) -> &str {
        &self.owner
    }
    pub fn subject(&self) -> Option<Subject> {
        self.subject
    }
    pub fn is_done(&self) -> bool {
        self.completed_at.is_some()
    }
    pub fn completed_at(&self) -> Option<DateTime<Utc>> {
        self.completed_at
    }
    pub fn announced_due_on(&self) -> Option<NaiveDate> {
        self.announced_due_on
    }
    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 1, d).unwrap()
    }

    fn task(due: NaiveDate) -> Task {
        Task::create(
            TaskId::new(),
            TaskDetails {
                title: "Call back".into(),
                notes: String::new(),
                due_on: due,
                owner: "alice".into(),
                subject: None,
            },
            Utc::now(),
        )
        .unwrap()
        .0
    }

    #[test]
    fn it_falls_due_once_and_only_while_open() {
        let mut t = task(day(5));
        assert_eq!(t.fall_due(day(4)), None);
        assert_eq!(t.fall_due(day(5)), Some(TaskEvent::Due));
        assert_eq!(t.fall_due(day(6)), None);
        let mut done = task(day(5));
        let _ = done.complete(Utc::now());
        assert_eq!(done.fall_due(day(5)), None);
    }

    #[test]
    fn completing_twice_changes_nothing() {
        let mut t = task(day(5));
        assert_eq!(t.complete(Utc::now()), Some(TaskEvent::Completed));
        assert_eq!(t.complete(Utc::now()), None);
        assert_eq!(t.reopen(), Some(TaskEvent::Reopened));
        assert_eq!(t.reopen(), None);
    }
}
