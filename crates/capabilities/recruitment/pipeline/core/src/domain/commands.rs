use super::{ApplicationId, Stage};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CreateApplication {
    pub candidate_id: Uuid,
    pub job_id: Uuid,
    pub stage: Stage,
    pub salary: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct MoveApplication {
    pub application_id: ApplicationId,
    pub stage: Stage,
    /// Replaces the offered salary when given; kept otherwise.
    pub salary: Option<i64>,
}
