use super::service::{ActivityService, subject_of};
use super::{
    ActivityFilter, ActivitySortKey, ActivityView, Expected, ListQuery, Listed, PageRequest,
    SubjectMatch, Version, events,
};
use crate::domain::{Activity, ActivityAction, ActivityDetails, ActivityId, Subject, SubjectKind};
use app_authz::{Plan, Principal};
use app_error::{AppError, AppResult};

impl ActivityService {
    pub fn now(&self) -> chrono::DateTime<chrono::Utc> {
        self.clock.now()
    }

    pub async fn log_activity(
        &self,
        principal: &Principal,
        subject: Subject,
        details: ActivityDetails,
    ) -> AppResult<ActivityView> {
        self.authorizer
            .authorize::<Activity>(principal, ActivityAction::Log)?;
        let (activity, event) = Activity::log(
            ActivityId::new(),
            subject,
            details,
            subject_of(principal)?,
            self.clock.now(),
        )?;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .activities
            .save(&mut tx, &activity, Expected::New)
            .await?;
        self.publisher
            .publish(&mut tx, events::activity_pending(&activity, version, event))
            .await?;
        tx.commit().await?;
        self.activity_view(activity.id()).await
    }

    pub async fn get_activity(
        &self,
        principal: &Principal,
        id: ActivityId,
    ) -> AppResult<ActivityView> {
        let plan = self
            .authorizer
            .authorize::<Activity>(principal, ActivityAction::View)?;
        self.load_activity(principal, &plan, id).await?;
        self.activity_view(id).await
    }

    pub async fn edit_activity(
        &self,
        principal: &Principal,
        id: ActivityId,
        details: ActivityDetails,
        expected: Version,
    ) -> AppResult<ActivityView> {
        let plan = self
            .authorizer
            .authorize::<Activity>(principal, ActivityAction::Edit)?;
        let mut activity = self.load_activity(principal, &plan, id).await?;
        let event = activity.edit(details)?;
        let mut tx = self.transactions.begin().await?;
        let version = self
            .activities
            .save(&mut tx, &activity, Expected::Version(expected))
            .await?;
        self.publisher
            .publish(&mut tx, events::activity_pending(&activity, version, event))
            .await?;
        tx.commit().await?;
        self.activity_view(id).await
    }

    pub async fn delete_activity(
        &self,
        principal: &Principal,
        id: ActivityId,
        expected: Version,
    ) -> AppResult<()> {
        let plan = self
            .authorizer
            .authorize::<Activity>(principal, ActivityAction::Delete)?;
        let current = self
            .activities
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("activity"))?;
        self.authorizer.check(principal, &plan, &current.entity)?;
        if current.version != expected {
            return Err(AppError::precondition_failed(
                "the activity was modified by someone else",
            ));
        }
        let event = current.entity.delete();
        let mut tx = self.transactions.begin().await?;
        self.activities.delete(&mut tx, id, expected).await?;
        self.publisher
            .publish(
                &mut tx,
                events::activity_pending(&current.entity, expected.next(), event),
            )
            .await?;
        tx.commit().await
    }

    pub async fn list_activities(
        &self,
        principal: &Principal,
        filter: ActivityFilter,
        query: ListQuery<ActivitySortKey>,
    ) -> AppResult<Listed<ActivityView>> {
        let rows = self
            .authorizer
            .rows::<Activity>(principal, ActivityAction::List)?;
        self.activities.list(&filter, &query, &rows).await
    }

    /// From crm's copy of candidates and clients, so a new one shows here once
    /// the worker has delivered its event.
    pub async fn search_subjects(
        &self,
        principal: &Principal,
        name: &str,
        kind: Option<SubjectKind>,
        page: PageRequest,
    ) -> AppResult<Listed<SubjectMatch>> {
        // Finding whom to log against is part of logging.
        self.authorizer
            .authorize::<Activity>(principal, ActivityAction::Log)?;
        self.subjects.search(name, kind, page).await
    }

    async fn load_activity(
        &self,
        principal: &Principal,
        plan: &Plan,
        id: ActivityId,
    ) -> AppResult<Activity> {
        let activity = self
            .activities
            .get(id)
            .await?
            .ok_or_else(|| AppError::not_found("activity"))?;
        self.authorizer.check(principal, plan, &activity.entity)?;
        Ok(activity.entity)
    }

    async fn activity_view(&self, id: ActivityId) -> AppResult<ActivityView> {
        self.activities
            .view(id)
            .await?
            .ok_or_else(|| AppError::not_found("activity"))
    }
}
