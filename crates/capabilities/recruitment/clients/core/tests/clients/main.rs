// The driver names `PgPool` to receive the per-test database, like `seed`.
#![allow(clippy::disallowed_types)]

mod driver;

mod behaviours {
    mod access;
    mod contacts;
    mod creating;
    mod directory;
    mod lifecycle;
    mod listing;
    mod reading;
    mod renaming;
    mod searching;
}
