// The driver names `PgPool` to receive the per-test database.
#![allow(clippy::disallowed_types)]

mod driver;

mod behaviours {
    mod copying;
    mod embedding;
    mod meaning;
    mod performance;
    mod ranking;
    mod scoping;
}
