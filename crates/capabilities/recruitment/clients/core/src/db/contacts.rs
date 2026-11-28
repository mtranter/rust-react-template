//! A client's contacts, read and written beside its row: a child has no
//! repository of its own.

use crate::domain::{Client, Contact};
use app_db::conn;
use app_error::{AppError, AppResult};
use app_persistence::Tx;
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

/// Each of `clients`' contacts, in the order they were given.
pub(super) async fn of(pool: &PgPool, clients: &[Uuid]) -> AppResult<HashMap<Uuid, Vec<Contact>>> {
    let rows = sqlx::query!(
        r#"
        SELECT client_id, id, name, title, email, phone FROM clients.client_contact
        WHERE client_id = ANY($1)
        ORDER BY client_id, position
        "#,
        clients,
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::internal)?;

    let mut contacts: HashMap<Uuid, Vec<Contact>> = HashMap::new();
    for row in rows {
        contacts
            .entry(row.client_id)
            .or_default()
            .push(Contact::restore(
                row.id.into(),
                row.name,
                row.title,
                row.email,
                row.phone,
            ));
    }
    Ok(contacts)
}

/// Replaces the stored contacts with `client`'s. Runs only once the client's
/// own row passed its version guard in the same `tx`.
pub(super) async fn replace(tx: &mut Tx, client: &Client) -> AppResult<()> {
    sqlx::query!(
        "DELETE FROM clients.client_contact WHERE client_id = $1",
        client.id().as_uuid(),
    )
    .execute(conn(tx))
    .await
    .map_err(AppError::internal)?;

    let contacts = client.contacts();
    let ids: Vec<Uuid> = contacts.iter().map(|c| c.id().as_uuid()).collect();
    let names: Vec<String> = contacts.iter().map(|c| c.name().to_string()).collect();
    let titles: Vec<Option<String>> = contacts.iter().map(|c| c.title().map(Into::into)).collect();
    let emails: Vec<Option<String>> = contacts.iter().map(|c| c.email().map(Into::into)).collect();
    let phones: Vec<Option<String>> = contacts.iter().map(|c| c.phone().map(Into::into)).collect();
    sqlx::query!(
        r#"
        INSERT INTO clients.client_contact (client_id, id, name, title, email, phone, position)
        SELECT $1, c.id, c.name, c.title, c.email, c.phone, c.position::integer
        FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[])
            WITH ORDINALITY AS c (id, name, title, email, phone, position)
        "#,
        client.id().as_uuid(),
        &ids,
        &names,
        &titles as &[Option<String>],
        &emails as &[Option<String>],
        &phones as &[Option<String>],
    )
    .execute(conn(tx))
    .await
    .map_err(AppError::internal)?;
    Ok(())
}
