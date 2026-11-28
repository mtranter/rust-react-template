use crate::driver::{Candidates, Refusal};
use app_authz::Principal;
use app_db::Columns;
use candidates::{CandidateColumns, seed};
use candidates_api::events::v1::CandidateRegistered;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn candidates_are_refused_to_a_caller_who_is_not_signed_in(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    candidates.sign_out();

    assert_eq!(
        candidates
            .register(&crate::driver::profile("Sprocket"))
            .await,
        Err(Refusal::NotSignedIn)
    );
    assert!(
        candidates
            .announced::<CandidateRegistered>()
            .await
            .is_empty()
    );
}

#[test]
fn every_candidate_attribute_has_a_column() {
    CandidateColumns::assert_every_attribute_is_mapped();
}

/// Keeps the list's SQL and the in-memory check of one candidate from drifting
/// apart, for every action and caller: rerun it after adding a scope or rule.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_scoped_query_holds_exactly_the_candidates_each_plan_allows(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    let principals = [
        Principal::user("someone", [crate::driver::USER]),
        Principal::user("someone", ["admin"]),
        Principal::user("someone", ["guest"]),
    ];

    app_authz::testing::assert_lists_agree(
        &candidates.authorizer(),
        &principals,
        &seed::candidates(),
        |candidate| candidate.id().as_uuid(),
        |scope| candidates.ids_where::<CandidateColumns>(scope),
    )
    .await;
}
