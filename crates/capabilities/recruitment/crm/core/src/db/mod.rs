//! The layer-wide `allow` below covers every file in `db/`.

#![allow(clippy::disallowed_types)]

mod activities;
mod leads;
mod migrations;
mod subjects;
mod tasks;

pub use activities::{ActivityColumns, PgActivityRepository};
pub use leads::{LeadColumns, PgLeadRepository};
pub use migrations::{MIGRATOR, SCHEMA, migrations};
pub use subjects::{COPY_CANDIDATES, COPY_CLIENTS, CandidateRows, ClientRows, PgSubjects};
pub use tasks::{PgTaskRepository, TaskColumns};

use crate::domain::{Subject, SubjectKind};
use app_error::{AppError, AppResult};
use uuid::Uuid;

pub(crate) fn subject_from(
    kind: Option<String>,
    id: Option<Uuid>,
    client_id: Option<Uuid>,
) -> AppResult<Option<Subject>> {
    match (kind, id) {
        (Some(kind), Some(id)) => {
            let kind = SubjectKind::parse(&kind).ok_or_else(|| {
                AppError::internal(std::io::Error::other(format!(
                    "unknown subject kind {kind}"
                )))
            })?;
            Ok(Some(Subject::restore(kind, id, client_id)))
        }
        _ => Ok(None),
    }
}

/// The subject's and its client's names from crm's copies, as SQL selecting
/// `subject_name` and `client_name` for a row aliased `r`.
pub(crate) const SUBJECT_NAMES: &str = "\
    CASE r.subject_kind \
        WHEN 'candidate' THEN (SELECT name FROM crm.candidate WHERE id = r.subject_id) \
        WHEN 'client' THEN (SELECT name FROM crm.client WHERE id = r.subject_id) \
        WHEN 'contact' THEN (SELECT name FROM crm.contact WHERE id = r.subject_id) \
    END AS subject_name, \
    (SELECT name FROM crm.client WHERE id = r.subject_client_id) AS client_name";
