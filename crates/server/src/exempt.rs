//! Secure by default (ADR 0040, 0047): every operation has a security requirement and names the
//! action it performs in its Module's `OPERATIONS`, but those listed here, each with why.
//!
//! - [`PUBLIC`]: no security requirement at all; anyone may call it.
//! - [`SIGNED_IN`]: a security requirement but no action, so any signed-in caller may call it and
//!   no grant can take it away.
//!
//! `composed_app.rs` fails on an operation in neither list and no `OPERATIONS`, on one listed
//! twice, and on a listed one whose security requirement doesn't match its list.

/// `(operation id, reason)`.
pub const PUBLIC: &[(&str, &str)] = &[
    (
        "register_user",
        "signing up makes the account the caller's token will name, so there is no user to authorize yet",
    ),
    (
        "get_theme",
        "the SPA themes itself before sign-in, and the theme holds nothing but CSS values (ADR 0051)",
    ),
];

/// `(operation id, reason)`.
pub const SIGNED_IN: &[(&str, &str)] = &[
    (
        "describe_domain",
        "it describes the kinds of record the app holds and how they relate, never a record, so an agent can learn the domain first (ADR 0056)",
    ),
    (
        "get_my_permissions",
        "it answers only what the caller may do, so revoking it would only hide the caller's own Apps",
    ),
    (
        "get_app_visibility",
        "the SPA reads it to draw any signed-in user's apps, and it holds only the ids of the hidden ones (ADR 0052)",
    ),
];
