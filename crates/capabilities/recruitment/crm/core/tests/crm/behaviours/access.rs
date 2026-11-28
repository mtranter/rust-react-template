use crate::driver::{Crm, Refusal, USER, candidate};
use app_authz::Principal;
use app_db::Columns;
use crm::{ActivityColumns, LeadColumns, TaskColumns, seed};
use crm_api::events::v1::ActivityLogged;
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn nothing_is_open_to_a_caller_who_is_not_signed_in(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    crm.sign_out();
    assert_eq!(
        crm.log_call(candidate(Uuid::new_v4()), "Hi").await,
        Err(Refusal::NotSignedIn)
    );
    assert!(crm.announced::<ActivityLogged>().await.is_empty());
}

#[test]
fn every_attribute_has_a_column() {
    ActivityColumns::assert_every_attribute_is_mapped();
    TaskColumns::assert_every_attribute_is_mapped();
    LeadColumns::assert_every_attribute_is_mapped();
}

fn principals() -> [Principal; 3] {
    [
        Principal::user("someone", [USER]),
        Principal::user("someone", ["admin"]),
        Principal::user("someone", ["guest"]),
    ]
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn scoped_queries_hold_exactly_what_each_plan_allows(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let authorizer = crm.authorizer();
    app_authz::testing::assert_lists_agree(
        &authorizer,
        &principals(),
        &seed::activities(),
        |a| a.id().as_uuid(),
        |scope| crm.ids_where::<ActivityColumns>("crm.activity", scope),
    )
    .await;
    app_authz::testing::assert_lists_agree(
        &authorizer,
        &principals(),
        &seed::tasks(),
        |t| t.id().as_uuid(),
        |scope| crm.ids_where::<TaskColumns>("crm.task", scope),
    )
    .await;
    app_authz::testing::assert_lists_agree(
        &authorizer,
        &principals(),
        &seed::leads(),
        |l| l.id().as_uuid(),
        |scope| crm.ids_where::<LeadColumns>("crm.lead", scope),
    )
    .await;
}
