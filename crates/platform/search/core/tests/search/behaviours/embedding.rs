use crate::driver::{ALICE, Model, Search};
use notes_api::seed::ALICE_NOTE_ID_SHOPPING_LIST;
use sqlx::PgPool;

async fn unembedded(search: &Search) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM search.entry WHERE embedding IS NULL")
        .fetch_one(&search.pool())
        .await
        .expect("count")
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn every_entry_is_embedded_and_unchanged_text_is_not_embedded_again(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert_eq!(unembedded(&search).await, 0);

    search
        .note(ALICE_NOTE_ID_SHOPPING_LIST, ALICE, "Shopping list", 2)
        .await;
    search.deliver().await;
    assert_eq!(search.embed().await, 0);

    search
        .note(ALICE_NOTE_ID_SHOPPING_LIST, ALICE, "Groceries", 3)
        .await;
    search.deliver().await;
    assert_eq!(search.embed().await, 1);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn renaming_an_author_re_embeds_them_and_their_notes(pool: PgPool) {
    let search = Search::seeded(pool).await;
    search.user(ALICE, "Alicia", 2).await;
    search.deliver().await;
    assert_eq!(search.embed().await, 2);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn without_its_model_search_still_finds_by_words(pool: PgPool) {
    let search = Search::with_model(pool, Model::Missing).await;
    assert_eq!(
        search.find("shopping list").await.titles().first(),
        Some(&"Shopping list")
    );
    assert_eq!(unembedded(&search).await, 5);
}
