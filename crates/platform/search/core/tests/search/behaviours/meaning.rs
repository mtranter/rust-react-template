//! With the real model, read from its local cache: `app-embedder` is built
//! without a downloader, so no network is involved (ADR 0058).

use crate::driver::{ALICE, Model, Search};
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_query_by_meaning_finds_a_title_sharing_no_word_with_it(pool: PgPool) {
    let search = Search::with_model(pool, Model::Local).await;
    for (i, title) in [
        "Standup minutes",
        "Bike repairs log",
        "Kitchen renovation budget",
        "Holiday packing",
        "Tax return 2026",
        "Garden planting schedule",
    ]
    .iter()
    .enumerate()
    {
        search
            .note(Uuid::from_u128(0x6000 + i as u128), ALICE, title, 1)
            .await;
    }
    search.settle().await;

    let found = search.find("meeting notes").await;
    let titles = found.titles();
    assert!(
        titles.iter().take(5).any(|t| *t == "Standup minutes"),
        "{titles:?}"
    );
}
