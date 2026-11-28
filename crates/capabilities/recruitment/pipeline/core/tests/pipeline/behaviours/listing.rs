use crate::driver::{Pipeline, Refusal};
use pipeline::seed::{
    APPLICATION_ID_FIRST, APPLICATION_ID_SECOND, APPLICATION_ID_THIRD, JOB_ID_FIRST,
};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn applications_are_listed_most_recent_first(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    let page = pipeline.list().await;
    assert_eq!(page.total, 3);
    assert_eq!(
        page.ids(),
        [
            APPLICATION_ID_THIRD.to_string(),
            APPLICATION_ID_SECOND.to_string(),
            APPLICATION_ID_FIRST.to_string()
        ]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn applications_narrow_by_job_and_stage_and_sort_by_candidate_name(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    let job = JOB_ID_FIRST.to_string();
    let page = pipeline
        .list_where(&[("jobId", &job), ("sort", "-candidateName")])
        .await
        .unwrap();
    assert_eq!(
        page.ids(),
        [
            APPLICATION_ID_SECOND.to_string(),
            APPLICATION_ID_FIRST.to_string()
        ]
    );
    let offers = pipeline.list_where(&[("stage", "offer")]).await.unwrap();
    assert_eq!(offers.ids(), [APPLICATION_ID_THIRD.to_string()]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn sorting_by_an_unknown_key_is_malformed(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline.list_where(&[("sort", "colour")]).await.err(),
        Some(Refusal::Malformed)
    );
}
