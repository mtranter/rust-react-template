// The driver names `PgPool` to receive the per-test database, like `seed`.
#![allow(clippy::disallowed_types)]

mod driver;

mod behaviours {
    mod copying;
    mod embedding;
    mod indexing;
    mod ranking;
    mod visibility;
}
