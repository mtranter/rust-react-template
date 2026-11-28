use super::Stage;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApplicationError {
    #[error("a candidate is required")]
    NoCandidate,
    #[error("a job is required")]
    NoJob,
    #[error("an application at {stage} needs the offered salary")]
    SalaryRequired { stage: &'static str },
    #[error("the salary must be a positive whole amount")]
    InvalidSalary,
    #[error("the application is already {stage}")]
    AlreadyAt { stage: &'static str },
    #[error("a placed application can't move to another stage")]
    AlreadyPlaced,
}

impl ApplicationError {
    pub(crate) fn salary_required(stage: Stage) -> Self {
        Self::SalaryRequired {
            stage: stage.as_str(),
        }
    }
}
