//! What this page answers, as sent in JSON.

use super::text::{self, Content};
use runique::prelude::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeaturePagesAnswer<Page> {
    pub pages: Vec<Page>,
    pub rebuild_configured: bool,
    pub modules_without_seed: Vec<&'static str>,
}

/// A page with its whole text.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPage<'a> {
    pub id: &'a str,
    pub key: &'a str,
    pub slug: ListedPageSlug<'a>,
    pub modules: &'a [String],
    pub content: &'a Content,
    pub published: bool,
    pub position: i32,
    pub updated_by: Option<&'a str>,
    pub created_at: String,
    pub updated_at: String,
    /// What keeps it from being published.
    pub missing: Vec<String>,
}

#[derive(Serialize)]
pub struct PagesAnswer<'a> {
    pub pages: Vec<ListedPage<'a>>,
}

#[derive(Serialize)]
pub struct ListedPage<'a> {
    pub key: &'a str,
    pub slug: ListedPageSlug<'a>,
    pub modules: &'a [String],
    pub text: text::Content,
}

#[derive(Serialize)]
pub struct ListedPageSlug<'a> {
    pub fr: &'a str,
    pub en: &'a str,
}

#[derive(Serialize)]
pub struct AddedPage<'a> {
    pub page: ShownPage<'a>,
}

#[derive(Serialize)]
pub struct PageAnswer<'a> {
    pub page: ShownPage<'a>,
}
