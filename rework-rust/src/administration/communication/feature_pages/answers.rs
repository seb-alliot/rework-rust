//! What this page answers, as sent in JSON.

use super::text;
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeaturePagesAnswer {
    pub pages: Vec<Value>,
    pub rebuild_configured: bool,
    pub modules_without_seed: Vec<String>,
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
pub struct AddedPage {
    pub page: Value,
}

#[derive(Serialize)]
pub struct PageAnswer {
    pub page: Value,
}
