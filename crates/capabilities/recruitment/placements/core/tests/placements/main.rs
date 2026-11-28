// The driver names `PgPool` to receive the per-test database, like `seed`.
#![allow(clippy::disallowed_types)]

mod driver;

mod behaviours {
    mod access;
    mod listing;
    mod placing;
    mod reading;
    mod reporting;
    mod updating;
}
