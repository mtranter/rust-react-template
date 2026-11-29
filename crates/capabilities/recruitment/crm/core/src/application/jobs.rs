use super::{TaskService, Tx};
use crate::domain::TaskId;
use app_authz::Principal;
use app_error::AppResult;
use app_persistence::{DeferredJob, Run};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Announce a task as due once its due date starts: deferred when a task is
/// made, edited or reopened, keyed by the task, so a new date reschedules it
/// and completing it cancels it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskFallsDue {
    pub task_id: Uuid,
}

impl DeferredJob for TaskFallsDue {
    const NAME: &'static str = "crm.task_falls_due";
}

impl TaskFallsDue {
    pub fn key(task: TaskId) -> String {
        task.to_string()
    }

    /// Midnight UTC of the due date: tasks are due by the day, not the hour.
    pub fn at(due_on: NaiveDate) -> DateTime<Utc> {
        due_on
            .and_hms_opt(0, 0, 0)
            .expect("midnight exists")
            .and_utc()
    }
}

#[async_trait]
impl Run<TaskFallsDue> for TaskService {
    async fn run(&self, tx: &mut Tx, job: TaskFallsDue) -> AppResult<()> {
        self.announce_due(&Principal::System, tx, TaskId::from_uuid(job.task_id))
            .await
    }
}
