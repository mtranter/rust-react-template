// The driver names `PgPool` to receive the per-test database, like `seed`.
#![allow(clippy::disallowed_types)]

mod driver;

mod behaviours {
    mod access;
    mod client_names;
    mod directory;
    mod listing;
    mod opening;
    mod reading;
    mod updating;
}
