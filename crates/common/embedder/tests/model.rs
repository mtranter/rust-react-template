//! Against the real model, so they need `scripts/fetch-embedder-model.sh` run
//! first: ignored by default. `scripts/embedder-offline-test.sh` runs them
//! with the network off, proving the model is never downloaded.

use app_embedder::DIMENSIONS;

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[test]
#[ignore = "needs the model on disk"]
fn embeds_by_meaning() {
    let e = app_embedder::local().unwrap();
    let v = e
        .embed(&[
            "meeting summary",
            "standup minutes",
            "quarterly tax invoice",
        ])
        .unwrap();
    assert_eq!(v.len(), 3);
    assert!(v.iter().all(|x| x.len() == DIMENSIONS));
    assert!(cosine(&v[0], &v[1]) > cosine(&v[0], &v[2]));
}

#[test]
#[ignore = "needs the model on disk"]
fn the_shared_embedder_loads_once() {
    let a = app_embedder::shared().unwrap();
    let b = app_embedder::shared().unwrap();
    assert!(std::sync::Arc::ptr_eq(&a, &b));
    assert_eq!(a.model(), app_embedder::MODEL);
}
