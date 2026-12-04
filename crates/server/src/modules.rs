//! The one place a module is registered: its `Endpoints` in the tuple and its
//! `module()` in the list (`make new-module` adds both; `make check-modules`
//! fails on a module missing from either). The platform's `access` comes first:
//! it grants from every module's policies, so it is built from this list; its
//! `assistant`, `connections`, `ui-settings` and `search` follow.

use crate::{Composition, config};
use app_module::Module;

/// What the server, `worker`, `migrate`, `seed` and `dump-spec` run.
pub struct Registered;

impl Composition for Registered {
    /// Nest sub-tuples past 12 entries, where std stops deriving `Default` for
    /// tuples (poem-openapi's own cap is 16).
    type Endpoints = (
        crate::DomainEndpoints,
        access::AccessEndpoints,
        assistant::AssistantEndpoints,
        connections::ConnectionsEndpoints,
        ui_settings::UiSettingsEndpoints,
        search::SearchEndpoints,
        users::UsersEndpoints,
        notes::NotesEndpoints,
        note_search::NoteSearchEndpoints,
    );

    fn modules() -> Vec<Module> {
        vec![
            access::module(Self::modules),
            assistant::module(config::agent),
            connections::module(),
            ui_settings::module(),
            search::module(search_sources),
            users::module(access::assignments),
            notes::module(users::directory, connections::clients),
            note_search::module(),
        ]
    }
}

/// What the action bar finds (ADR 0058): each Module's `-api` mapper, with its queue.
fn search_sources() -> search::Sources {
    search::Sources::new()
        .from::<users_api::search::UserSearch>("search.users")
        .from::<notes_api::search::NoteSearch>("search.notes")
}
