use crate::driver::Search;
use app_embedder::Embedder;
use sqlx::PgPool;
use std::sync::Arc;
use users_api::seed::USER_ID_ALICE;

async fn embedded(search: &Search) -> Vec<(String, Option<String>, bool)> {
    sqlx::query_as(
        "SELECT title, model, embedded_hash = text_hash FROM search.entry ORDER BY title",
    )
    .fetch_all(&search.pool())
    .await
    .unwrap()
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn the_worker_embeds_every_entry_once_and_again_only_when_its_text_changes(pool: PgPool) {
    let search = Search::seeded(pool).await;
    search.later(chrono::TimeDelta::minutes(1));
    search.run_pending_events().await;
    let first = embedded(&search).await;
    assert!(
        first
            .iter()
            .all(|(_, model, current)| model.as_deref() == Some("fake") && *current),
        "{first:?}"
    );

    let written = |title: &'static str| {
        let pool = search.pool();
        async move {
            sqlx::query_scalar::<_, String>("SELECT xmin::text FROM search.entry WHERE title = $1")
                .bind(title)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    let bike = written("Bike repairs").await;
    search
        .note_retitled(
            notes_api::seed::ALICE_NOTE_ID_SHOPPING_LIST,
            USER_ID_ALICE,
            "Groceries",
            2,
        )
        .await;
    search.later(chrono::TimeDelta::minutes(1));
    search.run_pending_events().await;

    assert!(
        embedded(&search)
            .await
            .iter()
            .all(|(_, _, current)| *current)
    );
    assert_eq!(written("Bike repairs").await, bike);
}

/// The real model, when fetched (`scripts/fetch-embedder-model.sh`): a query by meaning.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_query_by_meaning_finds_a_note_sharing_no_word_with_it(pool: PgPool) {
    let Ok(model) = app_embedder::local() else {
        eprintln!("skipped: no embedder model (run scripts/fetch-embedder-model.sh)");
        return;
    };
    let embedder: Arc<dyn Embedder> = model;
    let search = Search::with_embedder(pool, Some(embedder.clone())).await;
    for title in [
        "Standup minutes",
        "Quarterly budget review",
        "Bike lock combination",
        "Garden planting plan",
        "Recipe for lemon cake",
        "Flight booking reference",
    ] {
        search.note_written(USER_ID_ALICE, title).await;
    }
    search.run_pending_events().await;
    search.later(chrono::TimeDelta::minutes(1));
    search.run_pending_events().await;

    let found = search.titles("meeting notes").await;
    let top5 = &found[..found.len().min(5)];
    assert!(top5.contains(&"Standup minutes".to_owned()), "{found:?}");
}
