use crate::driver::{Jobs, Refusal};
use jobs::seed::{CLIENT_ID_FIRST, JOB_ID_FIRST, JOB_ID_SECOND};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn nothing_is_listed_until_the_copy_of_clients_has_caught_up(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    assert_eq!(jobs.list_where(&[]).await.err(), Some(Refusal::Unavailable));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn jobs_are_listed_most_recent_first(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.run_pending_events().await;
    let page = jobs.list().await;
    assert_eq!(page.total, 2);
    assert_eq!(
        page.ids(),
        [JOB_ID_SECOND.to_string(), JOB_ID_FIRST.to_string()]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn jobs_can_be_sorted_by_their_clients_name(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.run_pending_events().await;
    // "Acme Fintech" (first) before "Globex" (second).
    let page = jobs.list_sorted(&["clientName"]).await.unwrap();
    assert_eq!(
        page.ids(),
        [JOB_ID_FIRST.to_string(), JOB_ID_SECOND.to_string()]
    );
    let page = jobs.list_sorted(&["-clientName"]).await.unwrap();
    assert_eq!(
        page.ids(),
        [JOB_ID_SECOND.to_string(), JOB_ID_FIRST.to_string()]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn jobs_can_be_narrowed_by_client_status_and_skill(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.run_pending_events().await;
    let first = [JOB_ID_FIRST.to_string()];
    let second = [JOB_ID_SECOND.to_string()];

    let client = CLIENT_ID_FIRST.to_string();
    let by_client = jobs.list_where(&[("clientId", &client)]).await.unwrap();
    assert_eq!(by_client.ids(), first);
    assert_eq!(by_client.total, 1);
    let on_hold = jobs.list_where(&[("status", "on_hold")]).await.unwrap();
    assert_eq!(on_hold.ids(), second);
    let rust = jobs.list_where(&[("skill", "rust")]).await.unwrap();
    assert_eq!(rust.ids(), first);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn sorting_by_an_unknown_key_is_malformed(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    assert_eq!(
        jobs.list_sorted(&["colour"]).await.err(),
        Some(Refusal::Malformed)
    );
}
