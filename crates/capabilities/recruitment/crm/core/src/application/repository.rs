use super::{Expected, ListQuery, Listed, Tx, Version, Versioned};
use crate::domain::{Activity, ActivityId, Lead, LeadId, LeadStage, SubjectKind, Task, TaskId};
use app_authz::Rows;
use app_error::AppResult;
use chrono::NaiveDate;
use uuid::Uuid;

/// An activity with its subject's name, from crm's copy of candidates and
/// clients: `None` until the copy has it, or once it is gone.
#[derive(Debug, Clone)]
pub struct ActivityView {
    pub activity: Versioned<Activity>,
    pub subject_name: Option<String>,
    pub client_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TaskView {
    pub task: Versioned<Task>,
    pub subject_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivitySortKey {
    OccurredAt,
    CreatedAt,
}

#[derive(Debug, Clone, Default)]
pub struct ActivityFilter {
    pub subject: Option<(SubjectKind, Uuid)>,
    /// A client's own activities and its contacts'.
    pub client: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskSortKey {
    DueOn,
    CreatedAt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueWindow {
    /// Open and due on `today`.
    Today,
    /// Open and due before `today`.
    Overdue,
    /// Open and due on or before `today`.
    TodayOrOverdue,
    /// Open and due after `today`.
    Upcoming,
}

#[derive(Debug, Clone, Default)]
pub struct TaskFilter {
    pub owner: Option<String>,
    pub done: Option<bool>,
    pub due: Option<(DueWindow, NaiveDate)>,
    pub subject: Option<(SubjectKind, Uuid)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadSortKey {
    CreatedAt,
    Company,
    EstimatedValue,
}

#[derive(Debug, Clone, Default)]
pub struct LeadFilter {
    pub stage: Option<LeadStage>,
    pub owner: Option<String>,
}

/// Reads run on the pool; writes run in the caller's unit of work.
#[async_trait::async_trait]
pub trait ActivityRepository: Send + Sync {
    async fn get(&self, id: ActivityId) -> AppResult<Option<Versioned<Activity>>>;
    async fn view(&self, id: ActivityId) -> AppResult<Option<ActivityView>>;
    /// Most recent first unless sorted otherwise; only the rows `rows` holds.
    async fn list(
        &self,
        filter: &ActivityFilter,
        query: &ListQuery<ActivitySortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<ActivityView>>;
    async fn save(
        &self,
        tx: &mut Tx,
        activity: &Activity,
        expected: Expected,
    ) -> AppResult<Version>;
    async fn delete(&self, tx: &mut Tx, id: ActivityId, expected: Version) -> AppResult<()>;
}

#[async_trait::async_trait]
pub trait TaskRepository: Send + Sync {
    async fn get(&self, id: TaskId) -> AppResult<Option<Versioned<Task>>>;
    async fn view(&self, id: TaskId) -> AppResult<Option<TaskView>>;
    /// Soonest due first unless sorted otherwise.
    async fn list(
        &self,
        filter: &TaskFilter,
        query: &ListQuery<TaskSortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<TaskView>>;
    async fn save(&self, tx: &mut Tx, task: &Task, expected: Expected) -> AppResult<Version>;
}

#[async_trait::async_trait]
pub trait LeadRepository: Send + Sync {
    async fn get(&self, id: LeadId) -> AppResult<Option<Versioned<Lead>>>;
    /// Most recent first unless sorted otherwise.
    async fn list(
        &self,
        filter: &LeadFilter,
        query: &ListQuery<LeadSortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<Versioned<Lead>>>;
    async fn save(&self, tx: &mut Tx, lead: &Lead, expected: Expected) -> AppResult<Version>;
}
