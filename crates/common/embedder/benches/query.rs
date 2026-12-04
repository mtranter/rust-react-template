//! Query embedding latency (ADR 0058: under 20 ms on CPU). Measured, not
//! asserted: `cargo bench -p app-embedder`.

use std::time::Instant;

fn main() {
    let embedder = app_embedder::local().expect("load the model (scripts/fetch-embedder-model.sh)");
    let queries = [
        "ali",
        "meeting summary",
        "standup minutes from tuesday",
        "invoice for acme",
    ];
    for q in queries {
        embedder.embed(&[q]).unwrap();
    }
    let runs = 200;
    let mut times: Vec<f64> = (0..runs)
        .map(|i| {
            let start = Instant::now();
            embedder.embed(&[queries[i % queries.len()]]).unwrap();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "query embed over {runs} runs: p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms",
        times[runs / 2],
        times[runs * 95 / 100],
        times[runs - 1]
    );
}
