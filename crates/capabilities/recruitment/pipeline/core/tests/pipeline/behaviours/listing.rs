use crate::driver::{Pipeline, Refusal};
use pipeline::seed::{APPLICATION_ID_FIRST, APPLICATION_ID_SECOND};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn pipeline_are_listed_most_recent_first(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    let page = pipeline.list().await;
    assert_eq!(page.total, 2);
    assert_eq!(
        page.ids(),
        [
            APPLICATION_ID_SECOND.to_string(),
            APPLICATION_ID_FIRST.to_string()
        ]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn pipeline_can_be_sorted_by_name(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    let page = pipeline
        .list_sorted(&["name"])
        .await
        .expect("a known sort key");
    assert_eq!(
        page.ids(),
        [
            APPLICATION_ID_FIRST.to_string(),
            APPLICATION_ID_SECOND.to_string()
        ]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn sorting_by_an_unknown_key_is_malformed(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline.list_sorted(&["colour"]).await.err(),
        Some(Refusal::Malformed)
    );
}
