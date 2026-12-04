use app_authz::Filter;
use app_error::AppResult;

/// The entries of one Module's resource a caller may see: those whose attributes `filter` matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visible {
    pub resource: &'static str,
    pub action: &'static str,
    pub filter: Filter,
}

#[derive(Debug, Clone)]
pub struct Query {
    /// Trimmed and lowercased, at least [`MIN_CHARS`](super::MIN_CHARS) characters.
    pub text: String,
    /// Never empty: a caller who may see nothing isn't asked about.
    pub visible: Vec<Visible>,
    /// The text's embedding, when it is long enough to mean something.
    pub embedding: Option<Vec<f32>>,
    pub per_concept: i64,
    pub limit: i64,
}

/// A read model, assembled by a query, never saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub id: String,
    pub concept: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub app: String,
    pub route: String,
}

#[async_trait::async_trait]
pub trait Finder: Send + Sync {
    /// Best first.
    async fn find(&self, query: &Query) -> AppResult<Vec<Found>>;
}
