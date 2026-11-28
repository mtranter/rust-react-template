use crate::driver::{Pipeline, Refusal};
use pipeline::ApplicationId;
use pipeline::seed::{self, APPLICATION_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_application_can_be_found_by_its_id(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline.get(APPLICATION_ID_FIRST).await,
        Ok(seed::first_application().into())
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_application_is_not_found(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline.get(ApplicationId::new()).await,
        Err(Refusal::NotFound)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_malformed_application_id_is_invalid(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline.get("not-a-application-id").await,
        Err(Refusal::invalid([]))
    );
}
