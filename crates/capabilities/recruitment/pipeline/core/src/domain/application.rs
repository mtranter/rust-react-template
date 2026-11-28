use super::{
    ApplicationError, ApplicationEvent, ApplicationId, CreateApplication, MoveApplication, Stage,
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// A candidate put forward for a job. `candidate_id` and `job_id` are the
/// candidates and jobs modules' ids; at most one application per pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Application {
    id: ApplicationId,
    candidate_id: Uuid,
    job_id: Uuid,
    stage: Stage,
    salary: Option<i64>,
    created_at: DateTime<Utc>,
    stage_changed_at: DateTime<Utc>,
}

impl Application {
    pub fn create(
        id: ApplicationId,
        cmd: CreateApplication,
        now: DateTime<Utc>,
    ) -> Result<(Self, ApplicationEvent), ApplicationError> {
        if cmd.candidate_id.is_nil() {
            return Err(ApplicationError::NoCandidate);
        }
        if cmd.job_id.is_nil() {
            return Err(ApplicationError::NoJob);
        }
        let application = Self {
            id,
            candidate_id: cmd.candidate_id,
            job_id: cmd.job_id,
            stage: cmd.stage,
            salary: salary(cmd.stage, cmd.salary, None)?,
            created_at: now,
            stage_changed_at: now,
        };
        Ok((application, ApplicationEvent::Created))
    }

    /// On error the application is left unchanged.
    pub fn move_to(
        &mut self,
        cmd: MoveApplication,
        now: DateTime<Utc>,
    ) -> Result<ApplicationEvent, ApplicationError> {
        if self.stage == Stage::Placed {
            return Err(ApplicationError::AlreadyPlaced);
        }
        if self.stage == cmd.stage {
            return Err(ApplicationError::AlreadyAt {
                stage: cmd.stage.as_str(),
            });
        }
        self.salary = salary(cmd.stage, cmd.salary, self.salary)?;
        let from = self.stage;
        self.stage = cmd.stage;
        self.stage_changed_at = now;
        Ok(ApplicationEvent::StageChanged { from })
    }

    /// Skips invariants: for repositories rebuilding persisted state only.
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        id: ApplicationId,
        candidate_id: Uuid,
        job_id: Uuid,
        stage: Stage,
        salary: Option<i64>,
        created_at: DateTime<Utc>,
        stage_changed_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            candidate_id,
            job_id,
            stage,
            salary,
            created_at,
            stage_changed_at,
        }
    }

    pub fn id(&self) -> ApplicationId {
        self.id
    }

    pub fn candidate_id(&self) -> Uuid {
        self.candidate_id
    }

    pub fn job_id(&self) -> Uuid {
        self.job_id
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn salary(&self) -> Option<i64> {
        self.salary
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn stage_changed_at(&self) -> DateTime<Utc> {
        self.stage_changed_at
    }
}

fn salary(
    stage: Stage,
    given: Option<i64>,
    kept: Option<i64>,
) -> Result<Option<i64>, ApplicationError> {
    if given.is_some_and(|s| s <= 0) {
        return Err(ApplicationError::InvalidSalary);
    }
    let salary = given.or(kept);
    if stage.needs_salary() && salary.is_none() {
        return Err(ApplicationError::salary_required(stage));
    }
    Ok(salary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(stage: Stage, salary: Option<i64>) -> Result<Application, ApplicationError> {
        Application::create(
            ApplicationId::new(),
            CreateApplication {
                candidate_id: Uuid::new_v4(),
                job_id: Uuid::new_v4(),
                stage,
                salary,
            },
            Utc::now(),
        )
        .map(|(a, _)| a)
    }

    fn move_to(
        a: &mut Application,
        stage: Stage,
        salary: Option<i64>,
    ) -> Result<ApplicationEvent, ApplicationError> {
        a.move_to(
            MoveApplication {
                application_id: a.id(),
                stage,
                salary,
            },
            Utc::now(),
        )
    }

    #[test]
    fn an_offer_needs_a_positive_salary() {
        assert_eq!(
            create(Stage::Offer, None),
            Err(ApplicationError::SalaryRequired { stage: "offer" })
        );
        assert_eq!(
            create(Stage::Sourced, Some(0)),
            Err(ApplicationError::InvalidSalary)
        );
        let mut a = create(Stage::Interviewing, None).unwrap();
        assert_eq!(
            move_to(&mut a, Stage::Offer, None),
            Err(ApplicationError::SalaryRequired { stage: "offer" })
        );
        assert_eq!(a.stage(), Stage::Interviewing);
    }

    #[test]
    fn placing_keeps_the_offered_salary_and_says_where_it_came_from() {
        let mut a = create(Stage::Interviewing, None).unwrap();
        assert_eq!(
            move_to(&mut a, Stage::Offer, Some(90_000)),
            Ok(ApplicationEvent::StageChanged {
                from: Stage::Interviewing
            })
        );
        assert_eq!(
            move_to(&mut a, Stage::Placed, None),
            Ok(ApplicationEvent::StageChanged { from: Stage::Offer })
        );
        assert_eq!(a.salary(), Some(90_000));
    }

    #[test]
    fn a_placed_application_is_final_and_a_move_must_change_the_stage() {
        let mut a = create(Stage::Sourced, None).unwrap();
        assert_eq!(
            move_to(&mut a, Stage::Sourced, None),
            Err(ApplicationError::AlreadyAt { stage: "sourced" })
        );
        let mut placed = create(Stage::Placed, Some(1)).unwrap();
        assert_eq!(
            move_to(&mut placed, Stage::Rejected, None),
            Err(ApplicationError::AlreadyPlaced)
        );
    }
}
