//! The links that filter a list: `components/actions/filters.html`.
use runique::prelude::Serialize;

#[derive(Serialize)]
pub struct FilterLink {
    pub label: String,
    pub href: String,
    pub active: bool,
}

/// A filter with how many lines it keeps, when that is known.
#[derive(Serialize)]
pub struct CountedFilter {
    pub label: String,
    pub href: String,
    pub active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<String>,
}
