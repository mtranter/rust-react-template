use crate::driver::seeded_directory;
use clients::seed::CLIENT_ID_FIRST;
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_clients_fee_is_given_and_an_unknown_client_has_none(pool: PgPool) {
    let directory = seeded_directory(pool).await;
    assert_eq!(
        directory
            .fee_basis_points(CLIENT_ID_FIRST.as_uuid())
            .await
            .expect("lookup succeeds"),
        Some(2000)
    );
    assert_eq!(
        directory
            .fee_basis_points(Uuid::new_v4())
            .await
            .expect("lookup succeeds"),
        None
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn names_are_given_for_the_known_ids_only(pool: PgPool) {
    let directory = seeded_directory(pool).await;
    let names = directory
        .names(&[CLIENT_ID_FIRST.as_uuid(), Uuid::new_v4()])
        .await
        .expect("lookup succeeds");
    assert_eq!(names.len(), 1);
    assert_eq!(names[&CLIENT_ID_FIRST.as_uuid()], "First");
}
