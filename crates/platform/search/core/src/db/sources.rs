use super::{COPY_HIDDEN_APPS, EntryRows};
use app_db::Projecting;
use app_events::{Subscribable, Topic, TopicEnvelope};
use app_search::SearchMapper;
use app_persistence::Handlers;
use std::sync::Arc;

type Subscribe = Arc<dyn Fn(Handlers) -> Handlers + Send + Sync>;

/// The mappers whose entries search keeps, each with the queue feeding it:
/// the server lists them, as it passes any provider to its consumer.
#[derive(Clone, Default)]
pub struct Sources {
    queues: Vec<&'static str>,
    scopes: Vec<(&'static str, &'static str)>,
    subscribe: Vec<Subscribe>,
}

impl Sources {
    pub fn new() -> Self {
        Self::default()
    }

    /// `queue` (`search.<root>s`) is the projection's, stable forever: a new
    /// shape of entry is a new queue.
    pub fn from<M>(mut self, queue: &'static str) -> Self
    where
        M: SearchMapper,
        M::Topic: Subscribable<Envelope = TopicEnvelope<M::Topic>>,
    {
        assert!(
            !self.queues.contains(&queue),
            "two search sources on `{queue}`"
        );
        self.queues.push(queue);
        if !self.scopes.contains(&(M::RESOURCE, M::ACTION)) {
            self.scopes.push((M::RESOURCE, M::ACTION));
        }
        self.subscribe.push(Arc::new(move |handlers: Handlers| {
            handlers.project::<M::Topic>(queue, EntryRows::<M>::new(<M::Topic as Topic>::NAME))
        }));
        self
    }

    /// Every queue the copy is served from, the hidden apps' included.
    pub fn queues(&self) -> &'static [&'static str] {
        let mut queues = self.queues.clone();
        queues.push(COPY_HIDDEN_APPS);
        // Built a handful of times per process, at start.
        Box::leak(queues.into_boxed_slice())
    }

    pub fn scopes(&self) -> Arc<[(&'static str, &'static str)]> {
        self.scopes.clone().into()
    }

    pub fn subscribe(&self, handlers: Handlers) -> Handlers {
        self.subscribe.iter().fold(handlers, |h, s| s(h))
    }
}
