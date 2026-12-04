use crate::application::Found;
use poem_openapi::Object;

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct SearchEntry {
    /// The record's id in its own Module.
    pub id: String,
    /// What kind of record it is ("Notes", "People"): entries are grouped by it.
    pub concept: String,
    pub title: String,
    #[oai(skip_serializing_if_is_none)]
    pub subtitle: Option<String>,
    /// The id of the App that shows it.
    pub app: String,
    /// Where in the app the record is.
    pub route: String,
}

impl From<Found> for SearchEntry {
    fn from(f: Found) -> Self {
        Self {
            id: f.id,
            concept: f.concept,
            title: f.title,
            subtitle: f.subtitle,
            app: f.app,
            route: f.route,
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct SearchResults {
    /// Best first.
    pub entries: Vec<SearchEntry>,
}
