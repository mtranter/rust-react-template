use crate::driver::{Crm, ME, Refusal, USER};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use chrono::TimeDelta;
use crm::seed;
use crm_api::events::v1::{TaskCompleted, TaskCreated, TaskDue};
use serde_json::json;
use sqlx::PgPool;

/// The drivers' clock starts at 2025-01-02T00:00Z; the seeded task was due 2025-01-01.
const TODAY: &str = "2025-01-02";
const TOMORROW: &str = "2025-01-03";

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_task_is_owned_by_its_maker_unless_named(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let mine = crm.create_task("Call back", TODAY).await.unwrap();
    assert_json_matches!(mine, "$.owner", ME);
    assert_json_matches!(mine, "$.done", false);
    let theirs = crm
        .post(
            "tasks",
            json!({ "title": "Chase", "dueOn": TODAY, "owner": "bob" }),
        )
        .await
        .unwrap();
    assert_json_matches!(theirs, "$.owner", "bob");
    assert_eq!(crm.announced::<TaskCreated>().await.len(), 2);
    assert_eq!(
        crm.create_task("Bad", "tomorrow").await,
        Err(Refusal::invalid(["dueOn"]))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn my_tasks_are_my_open_ones_due_today_or_overdue(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let today = crm.create_task("Today", TODAY).await.unwrap();
    crm.create_task("Later", TOMORROW).await.unwrap();
    crm.post(
        "tasks",
        json!({ "title": "Bob's", "dueOn": TODAY, "owner": "bob" }),
    )
    .await
    .unwrap();

    let mine = crm.list("tasks/mine", &[]).await.unwrap();
    assert_eq!(
        mine.ids(),
        [seed::TASK_ID_FIRST.to_string(), today.id().to_string()]
    );
    let overdue = crm.list("tasks/mine", &[("due", "overdue")]).await.unwrap();
    assert_eq!(overdue.ids(), [seed::TASK_ID_FIRST.to_string()]);

    crm.put(
        format!("tasks/{}/done", today.id()),
        1,
        json!({ "done": true }),
    )
    .await
    .unwrap();
    let mine = crm.list("tasks/mine", &[("due", "today")]).await.unwrap();
    assert_eq!(mine.total, 0);
    let done = crm.list("tasks", &[("done", "true")]).await.unwrap();
    assert_eq!(done.ids(), [today.id().to_string()]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn completing_is_announced_once_and_reopening_undoes_it(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let path = format!("tasks/{}/done", seed::TASK_ID_FIRST);
    let done = crm.put(&path, 1, json!({ "done": true })).await.unwrap();
    assert_json_matches!(done, "$.done", true);
    let again = crm.put(&path, 2, json!({ "done": true })).await.unwrap();
    assert_json_matches!(again, "$.version", "2");
    assert_eq!(crm.announced::<TaskCompleted>().await.len(), 1);
    let open = crm.put(&path, 2, json!({ "done": false })).await.unwrap();
    assert_json_matches!(open, "$.done", false);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_task_falls_due_when_its_day_starts_if_still_open(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let tomorrow = crm.create_task("Chase", TOMORROW).await.unwrap();
    let closed = crm.create_task("Closed", TOMORROW).await.unwrap();
    crm.put(
        format!("tasks/{}/done", closed.id()),
        1,
        json!({ "done": true }),
    )
    .await
    .unwrap();

    crm.run_pending_events().await;
    assert!(crm.announced::<TaskDue>().await.is_empty());

    crm.later(TimeDelta::days(1));
    crm.run_pending_events().await;
    let due = crm.announced::<TaskDue>().await;
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].0, Version::from_i64(2));
    assert_eq!(due[0].1.entity.id.to_string(), tomorrow.id());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn anyone_with_a_grant_works_every_task(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    crm.sign_in_as("bob", &[USER]);
    let shown = crm
        .get(format!("tasks/{}", seed::TASK_ID_FIRST))
        .await
        .unwrap();
    assert_json_matches!(shown, "$.owner", ME);
    assert_eq!(crm.list("tasks/mine", &[]).await.unwrap().total, 0);
}
