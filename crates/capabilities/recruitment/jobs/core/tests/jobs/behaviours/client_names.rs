use crate::driver::{CLIENT_NAME_FIRST, Jobs};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use jobs::seed::{CLIENT_ID_FIRST, JOB_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_renamed_client_shows_by_its_new_name_once_its_event_is_delivered(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.run_pending_events().await;

    jobs.client_renamed(CLIENT_ID_FIRST, "Initech", Version::FIRST.next())
        .await;
    assert_json_matches!(
        jobs.get(JOB_ID_FIRST).await.unwrap(),
        "$.clientName",
        CLIENT_NAME_FIRST
    );

    jobs.run_pending_events().await;
    assert_json_matches!(
        jobs.get(JOB_ID_FIRST).await.unwrap(),
        "$.clientName",
        "Initech"
    );
}
