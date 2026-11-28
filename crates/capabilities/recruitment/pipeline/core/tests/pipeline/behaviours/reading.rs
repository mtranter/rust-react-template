use crate::driver::{CANDIDATE_NAME_FIRST, JOB_TITLE_FIRST, Pipeline, Refusal, application_json};
use pipeline::ApplicationId;
use pipeline::seed::{self, APPLICATION_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_application_can_be_found_by_its_id(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline.get(APPLICATION_ID_FIRST).await,
        Ok(application_json(
            &seed::first_application(),
            Some(CANDIDATE_NAME_FIRST),
            Some(JOB_TITLE_FIRST)
        ))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_or_malformed_application_is_refused(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline.get(ApplicationId::new()).await,
        Err(Refusal::NotFound)
    );
    assert_eq!(pipeline.get("nope").await, Err(Refusal::invalid([])));
}
