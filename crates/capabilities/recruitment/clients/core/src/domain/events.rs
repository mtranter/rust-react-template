/// What happened to a [`Client`](super::Client), as its transitions decide; the
/// service announces each one as the matching `clients_api` event.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientEvent {
    Created,
    Updated,
}
