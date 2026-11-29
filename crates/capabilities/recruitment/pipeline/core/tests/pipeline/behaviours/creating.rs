use crate::driver::{CANDIDATE_NAME_SECOND, JOB_TITLE_SECOND, Pipeline, Refusal};
use app_events::EventPayload;
use app_persistence::Version;
use app_test_support::{assert_json_exists, assert_json_matches};
use pipeline::seed::{CANDIDATE_ID_FIRST, CANDIDATE_ID_SECOND, JOB_ID_FIRST, JOB_ID_SECOND};
use pipeline_api::events::v1::{self, ApplicationCreated};
use serde_json::{Value, json};
use sqlx::PgPool;

fn body(candidate: uuid::Uuid, job: uuid::Uuid) -> Value {
    json!({ "candidateId": candidate.to_string(), "jobId": job.to_string() })
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_created_application_starts_sourced_with_its_names(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;

    let created = pipeline
        .create(body(CANDIDATE_ID_SECOND, JOB_ID_SECOND))
        .await
        .unwrap();

    assert_json_exists!(created, "$.id");
    assert_json_matches!(created, "$.stage", "sourced");
    assert_json_matches!(created, "$.candidateName", CANDIDATE_NAME_SECOND);
    assert_json_matches!(created, "$.jobTitle", JOB_TITLE_SECOND);
    assert_eq!(pipeline.get(created.id()).await, Ok(created));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn creating_an_application_announces_it(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;

    let created = pipeline
        .create(body(CANDIDATE_ID_SECOND, JOB_ID_SECOND))
        .await
        .unwrap();

    assert_eq!(
        pipeline.announced::<ApplicationCreated>().await,
        [(
            Version::FIRST,
            EventPayload::new(v1::Application {
                id: created.id().parse().unwrap(),
                candidate_id: CANDIDATE_ID_SECOND,
                job_id: JOB_ID_SECOND,
                stage: "sourced".into(),
                previous_stage: None,
                salary: None,
            })
        )]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_candidate_has_one_application_per_job(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline
            .create(body(CANDIDATE_ID_FIRST, JOB_ID_FIRST))
            .await,
        Err(Refusal::Conflict)
    );
    assert!(pipeline.announced::<ApplicationCreated>().await.is_empty());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_application_at_offer_needs_a_salary(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    let mut offer = body(CANDIDATE_ID_SECOND, JOB_ID_SECOND);
    offer["stage"] = json!("offer");
    assert_eq!(
        pipeline.create(offer).await,
        Err(Refusal::invalid(["salary"]))
    );
    assert_eq!(
        pipeline
            .create(json!({ "candidateId": "x", "jobId": JOB_ID_SECOND.to_string() }))
            .await,
        Err(Refusal::invalid(["candidateId"]))
    );
    assert_eq!(pipeline.list().await.total, 3);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_application_for_an_unknown_candidate_or_job_is_refused(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline
            .create(body(uuid::Uuid::new_v4(), JOB_ID_SECOND))
            .await,
        Err(Refusal::invalid(["candidateId"]))
    );
    assert_eq!(
        pipeline
            .create(body(CANDIDATE_ID_SECOND, uuid::Uuid::new_v4()))
            .await,
        Err(Refusal::invalid(["jobId"]))
    );
    assert!(pipeline.announced::<ApplicationCreated>().await.is_empty());
    assert_eq!(pipeline.list().await.total, 3);
}
