use super::Stage;

/// What happened to an [`Application`](super::Application), as its transitions
/// decide; the service announces each one as the matching `pipeline_api` event.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationEvent {
    Created,
    StageChanged { from: Stage },
}
