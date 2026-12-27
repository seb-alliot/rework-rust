//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPageOfState {
    pub id: String,
    pub kind: &'static str,
    pub slug: String,
    pub title: String,
    pub parent_id: Option<String>,
    pub sort_order: i32,
    pub tags: Vec<String>,
    pub visibility: &'static str,
    pub published_at: Option<String>,
    pub first_published_at: Option<String>,
    pub scheduled_at: Option<String>,
    pub has_unpublished_changes: bool,
    pub archived_at: Option<String>,
    pub author_id: String,
    pub last_edited_by_id: Option<String>,
    pub updated_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownModule {
    pub site: bool,
    #[serde(rename = "site_wiki")]
    pub site_wiki: bool,
    #[serde(rename = "site_blog")]
    pub site_blog: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateAnswer<'a> {
    pub site: Option<Value>,
    pub preview_url: Option<String>,
    pub pages: Vec<ShownPageOfState>,
    pub rights: StateRights,
    pub modules: ShownModule,
    pub base_url: String,
    pub suggested_slug: Option<String>,
    pub templates: [&'a str; 6],
    pub guild: Option<ShownServer<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateRights {
    pub manage: bool,
    pub wiki: bool,
    pub blog: bool,
    pub moderate_comments: bool,
    pub view_stats: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownServer<'a> {
    pub name: &'a str,
    pub icon_url: Option<String>,
    pub banner_url: Option<String>,
}
