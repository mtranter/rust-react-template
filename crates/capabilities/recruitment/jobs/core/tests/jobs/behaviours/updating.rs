use crate::driver::{Jobs, Refusal, job_request};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use jobs::JobId;
use jobs::seed::{CLIENT_ID_SECOND, JOB_ID_FIRST};
use jobs_api::events::v1::JobUpdated;
use serde_json::json;
use sqlx::PgPool;

fn filled() -> serde_json::Value {
    let mut body = job_request(CLIENT_ID_SECOND, "Staff Engineer");
    body["status"] = json!("filled");
    body["workplace"] = json!("remote");
    body
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_update_replaces_the_details_and_moves_the_status(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;

    let updated = jobs.update(JOB_ID_FIRST, 1, filled()).await.unwrap();

    assert_json_matches!(updated, "$.title", "Staff Engineer");
    assert_json_matches!(updated, "$.status", "filled");
    assert_json_matches!(updated, "$.workplace", "remote");
    assert_json_matches!(updated, "$.clientId", CLIENT_ID_SECOND.to_string());
    assert_json_matches!(updated, "$.version", "2");
    assert_eq!(jobs.get(JOB_ID_FIRST).await, Ok(updated));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn updating_a_job_announces_it_at_its_new_version(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.update(JOB_ID_FIRST, 1, filled()).await.unwrap();

    let found = jobs.announced::<JobUpdated>().await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, Version::FIRST.next());
    assert_eq!(found[0].1.entity.status, "filled");
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_stale_update_is_refused_and_changes_nothing(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.update(JOB_ID_FIRST, 1, filled()).await.unwrap();

    assert_eq!(
        jobs.update(JOB_ID_FIRST, 1, job_request(CLIENT_ID_SECOND, "Other"))
            .await,
        Err(Refusal::Stale)
    );
    assert_json_matches!(
        jobs.get(JOB_ID_FIRST).await.unwrap(),
        "$.title",
        "Staff Engineer"
    );
    assert_eq!(jobs.announced::<JobUpdated>().await.len(), 1);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_update_needs_if_match(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    assert_eq!(
        jobs.update_without_precondition(JOB_ID_FIRST, filled())
            .await,
        Err(Refusal::PreconditionRequired)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn updating_an_unknown_job_is_not_found(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    assert_eq!(
        jobs.update(JobId::new(), 1, filled()).await,
        Err(Refusal::NotFound)
    );
}
