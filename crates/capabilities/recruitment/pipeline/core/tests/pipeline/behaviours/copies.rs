use crate::driver::{CANDIDATE_NAME_FIRST, Pipeline, Refusal};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use pipeline::seed::{APPLICATION_ID_FIRST, CANDIDATE_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn the_board_is_unavailable_until_the_copies_have_caught_up(pool: PgPool) {
    let pipeline = Pipeline::seeded_behind(pool).await;
    assert_eq!(
        pipeline.list_where(&[]).await.err(),
        Some(Refusal::Unavailable)
    );
    pipeline.run_pending_events().await;
    assert_eq!(pipeline.list().await.total, 3);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_renamed_candidate_shows_by_its_new_name_once_delivered(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;

    pipeline
        .candidate_renamed(CANDIDATE_ID_FIRST, "Ada King", Version::FIRST.next())
        .await;
    assert_json_matches!(
        pipeline.get(APPLICATION_ID_FIRST).await.unwrap(),
        "$.candidateName",
        CANDIDATE_NAME_FIRST
    );

    pipeline.run_pending_events().await;
    assert_json_matches!(
        pipeline.get(APPLICATION_ID_FIRST).await.unwrap(),
        "$.candidateName",
        "Ada King"
    );
}
