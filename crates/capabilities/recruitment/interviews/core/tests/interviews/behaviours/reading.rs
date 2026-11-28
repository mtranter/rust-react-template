use crate::driver::{Interviews, Refusal, interview_json};
use app_test_support::assert_json_matches;
use interviews::InterviewId;
use interviews::seed::{self, INTERVIEW_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_interview_is_found_with_its_candidate_and_job(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;
    assert_eq!(
        interviews.get(INTERVIEW_ID_FIRST).await,
        Ok(interview_json(&seed::first_interview(), 1))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_interview_is_found_before_the_copies_catch_up(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    let found = interviews.get(INTERVIEW_ID_FIRST).await.unwrap();
    assert_json_matches!(found, "$.candidateName", serde_json::Value::Null);
    assert_json_matches!(found, "$.status", "completed");
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_interview_is_not_found(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    assert_eq!(
        interviews.get(InterviewId::new()).await,
        Err(Refusal::NotFound)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_malformed_interview_id_is_invalid(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    assert_eq!(
        interviews.get("not-an-interview-id").await,
        Err(Refusal::invalid([]))
    );
}
