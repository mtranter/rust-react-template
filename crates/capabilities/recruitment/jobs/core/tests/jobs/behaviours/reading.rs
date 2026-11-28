use crate::driver::{CLIENT_NAME_FIRST, Jobs, Refusal, job_json};
use jobs::JobId;
use jobs::seed::{self, JOB_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_job_can_be_found_by_its_id_with_its_clients_name(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.run_pending_events().await;
    assert_eq!(
        jobs.get(JOB_ID_FIRST).await,
        Ok(job_json(&seed::first_job(), Some(CLIENT_NAME_FIRST)))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_job_whose_client_is_not_yet_known_has_no_client_name(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    assert_eq!(
        jobs.get(JOB_ID_FIRST).await,
        Ok(job_json(&seed::first_job(), None))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_job_is_not_found(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    assert_eq!(jobs.get(JobId::new()).await, Err(Refusal::NotFound));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_malformed_job_id_is_invalid(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    assert_eq!(jobs.get("not-a-job-id").await, Err(Refusal::invalid([])));
}
