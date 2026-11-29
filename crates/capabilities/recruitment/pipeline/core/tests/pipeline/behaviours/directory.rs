use crate::driver::seeded_directory;
use pipeline::seed::{APPLICATION_ID_FIRST, CANDIDATE_ID_FIRST, JOB_ID_FIRST};
use pipeline_api::ApplicationRef;
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_application_is_given_with_its_candidate_job_and_stage(pool: PgPool) {
    let directory = seeded_directory(pool).await;
    assert_eq!(
        directory
            .application(APPLICATION_ID_FIRST.as_uuid())
            .await
            .expect("lookup succeeds"),
        Some(ApplicationRef::new(
            CANDIDATE_ID_FIRST,
            JOB_ID_FIRST,
            "interviewing"
        ))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_application_is_none(pool: PgPool) {
    let directory = seeded_directory(pool).await;
    assert_eq!(
        directory
            .application(Uuid::new_v4())
            .await
            .expect("lookup succeeds"),
        None
    );
}
