use crate::driver::{Candidates, Refusal};
use candidates::CandidateId;
use candidates::seed::{self, CANDIDATE_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_candidate_can_be_found_by_its_id(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    assert_eq!(
        candidates.get(CANDIDATE_ID_FIRST).await,
        Ok(seed::first_candidate().into())
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_candidate_is_not_found(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    assert_eq!(
        candidates.get(CandidateId::new()).await,
        Err(Refusal::NotFound)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_malformed_candidate_id_is_invalid(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    assert_eq!(
        candidates.get("not-a-candidate-id").await,
        Err(Refusal::invalid([]))
    );
}
