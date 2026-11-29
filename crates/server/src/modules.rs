//! The one place a module is registered: its `Endpoints` in the tuple and its
//! `module()` in the list (`make new-module` adds both; `make check-modules`
//! fails on a module missing from either). The platform's `access` comes first:
//! it grants from every module's policies, so it is built from this list; its
//! `assistant`, `connections` and `ui-settings` follow.

use crate::{Composition, config};
use app_module::Module;

/// What the server, `worker`, `migrate`, `seed` and `dump-spec` run.
pub struct Registered;

impl Composition for Registered {
    /// Nest sub-tuples past 12 entries, where std stops deriving `Default` for
    /// tuples (poem-openapi's own cap is 16).
    type Endpoints = (
        access::AccessEndpoints,
        assistant::AssistantEndpoints,
        connections::ConnectionsEndpoints,
        ui_settings::UiSettingsEndpoints,
        users::UsersEndpoints,
        notes::NotesEndpoints,
        note_search::NoteSearchEndpoints,
        (
            clients::ClientsEndpoints,
            candidates::CandidatesEndpoints,
            crm::CrmEndpoints,
            jobs::JobsEndpoints,
            pipeline::PipelineEndpoints,
            interviews::InterviewsEndpoints,
            placements::PlacementsEndpoints,
        ),
    );

    fn modules() -> Vec<Module> {
        vec![
            access::module(Self::modules),
            assistant::module(config::agent),
            connections::module(),
            ui_settings::module(),
            users::module(access::assignments),
            notes::module(users::directory, connections::clients),
            note_search::module(),
            clients::module(),
            candidates::module(),
            crm::module(),
            jobs::module(),
            pipeline::module(candidates::directory, jobs::directory),
            interviews::module(pipeline::directory, candidates::directory, jobs::directory),
            placements::module(candidates::directory, jobs::directory, clients::directory),
        ]
    }
}
