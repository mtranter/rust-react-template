use super::service::subject_of;
use super::{
    CrmService, Expected, ListQuery, Listed, TaskFallsDue, TaskFilter, TaskSortKey, TaskView, Tx,
    Version, Versioned, events,
};
use crate::domain::{Task, TaskAction, TaskDetails, TaskEvent, TaskId};
use app_authz::{Plan, Principal};
use app_error::{AppError, AppResult};

/// What a caller sends to make or edit a task: with no owner, the caller owns it.
pub struct TaskInput {
    pub title: String,
    pub notes: String,
    pub due_on: chrono::NaiveDate,
    pub owner: Option<String>,
    pub subject: Option<crate::domain::Subject>,
}

impl TaskInput {
    fn details(self, principal: &Principal) -> AppResult<TaskDetails> {
        let owner = match self.owner {
            Some(owner) if !owner.trim().is_empty() => owner,
            _ => subject_of(principal)?,
        };
        Ok(TaskDetails {
            title: self.title,
            notes: self.notes,
            due_on: self.due_on,
            owner,
            subject: self.subject,
        })
    }
}

impl CrmService {
    pub async fn create_task(
        &self,
        principal: &Principal,
        input: TaskInput,
    ) -> AppResult<TaskView> {
        self.authorizer
            .authorize::<Task>(principal, TaskAction::Create)?;
        let (task, event) =
            Task::create(TaskId::new(), input.details(principal)?, self.clock.now())?;
        let mut tx = self.transactions.begin().await?;
        let version = self.tasks.save(&mut tx, &task, Expected::New).await?;
        self.publisher
            .publish(&mut tx, events::task_pending(&task, version, event))
            .await?;
        self.schedule_due(&mut tx, &task).await?;
        tx.commit().await?;
        self.task_view(task.id()).await
    }

    pub async fn get_task(&self, principal: &Principal, id: TaskId) -> AppResult<TaskView> {
        let plan = self
            .authorizer
            .authorize::<Task>(principal, TaskAction::View)?;
        self.load_task(principal, &plan, id).await?;
        self.task_view(id).await
    }

    pub async fn edit_task(
        &self,
        principal: &Principal,
        id: TaskId,
        input: TaskInput,
        expected: Version,
    ) -> AppResult<TaskView> {
        let plan = self
            .authorizer
            .authorize::<Task>(principal, TaskAction::Edit)?;
        let details = input.details(principal)?;
        self.change_task(principal, &plan, id, expected, |task| {
            task.edit(details).map(Some)
        })
        .await
    }

    /// Marks it done, or open again; doing so to a task already so changes nothing.
    pub async fn set_task_done(
        &self,
        principal: &Principal,
        id: TaskId,
        done: bool,
        expected: Version,
    ) -> AppResult<TaskView> {
        let plan = self
            .authorizer
            .authorize::<Task>(principal, TaskAction::Complete)?;
        let now = self.clock.now();
        self.change_task(principal, &plan, id, expected, |task| {
            Ok(if done {
                task.complete(now)
            } else {
                task.reopen()
            })
        })
        .await
    }

    pub async fn list_tasks(
        &self,
        principal: &Principal,
        filter: TaskFilter,
        query: ListQuery<TaskSortKey>,
    ) -> AppResult<Listed<TaskView>> {
        let rows = self.authorizer.rows::<Task>(principal, TaskAction::List)?;
        self.tasks.list(&filter, &query, &rows).await
    }

    /// The caller's subject, for "my tasks".
    pub fn me(&self, principal: &Principal) -> AppResult<String> {
        subject_of(principal)
    }

    pub fn today(&self) -> chrono::NaiveDate {
        self.clock.now().date_naive()
    }

    /// Announces `TaskDue` for the task in `tx` if it is open and its date has
    /// come; a stale job (done, moved later, gone) does nothing.
    pub async fn announce_due(
        &self,
        principal: &Principal,
        tx: &mut Tx,
        id: TaskId,
    ) -> AppResult<()> {
        let plan = self
            .authorizer
            .authorize::<Task>(principal, TaskAction::Edit)?;
        let Some(Versioned {
            entity: mut task,
            version,
        }) = self.tasks.get(id).await?
        else {
            return Ok(());
        };
        self.authorizer.check(principal, &plan, &task)?;
        let Some(event) = task.fall_due(self.today()) else {
            return Ok(());
        };
        let version = self
            .tasks
            .save(tx, &task, Expected::Version(version))
            .await?;
        self.publisher
            .publish(tx, events::task_pending(&task, version, event))
            .await
    }

    async fn change_task(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: TaskId,
        expected: Version,
        change: impl FnOnce(&mut Task) -> Result<Option<TaskEvent>, crate::domain::CrmError>,
    ) -> AppResult<TaskView> {
        let mut task = self.load_task(principal, plan, id).await?;
        let Some(event) = change(&mut task)? else {
            return self.task_view(id).await;
        };
        let mut tx = self.transactions.begin().await?;
        let version = self
            .tasks
            .save(&mut tx, &task, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::task_pending(&task, version, event))
            .await?;
        self.schedule_due(&mut tx, &task).await?;
        tx.commit().await?;
        self.task_view(id).await
    }

    /// Defers `TaskDue` to its due date while it is open, else cancels it.
    async fn schedule_due(&self, tx: &mut Tx, task: &Task) -> AppResult<()> {
        let key = TaskFallsDue::key(task.id());
        if task.is_done() {
            return self.deferred.cancel::<TaskFallsDue>(tx, key).await;
        }
        let job = TaskFallsDue {
            task_id: task.id().as_uuid(),
        };
        self.deferred
            .defer(tx, key, TaskFallsDue::at(task.due_on()), &job)
            .await
    }

    async fn load_task(&self, principal: &Principal, plan: &Plan, id: TaskId) -> AppResult<Task> {
        let task = self
            .tasks
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("task"))?;
        self.authorizer.check(principal, plan, &task.entity)?;
        Ok(task.entity)
    }

    async fn task_view(&self, id: TaskId) -> AppResult<TaskView> {
        self.tasks
            .view(id)
            .await?
            .ok_or_else(|| AppError::not_found("task"))
    }
}

impl CrmService {
    pub fn now(&self) -> chrono::DateTime<chrono::Utc> {
        self.clock.now()
    }
}
