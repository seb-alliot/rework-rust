//! What our routes answer about the sites and their reports.
use runique::prelude::*;

use super::page_content::Count;

#[derive(Deserialize)]
pub(super) struct Reports {
    pub(super) reports: Vec<Report>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    pub(super) id: String,
    pub(super) site_id: String,
    pub(super) path: String,
    pub(super) reason: String,
    pub(super) details: Option<String>,
    pub(super) status: String,
    pub(super) created_at: DateTime<Utc>,
    pub(super) site: Option<ReportedSite>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReportedSite {
    pub(super) slug: String,
    pub(super) suspended_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub(super) struct Templates {
    pub(super) templates: Vec<Shared>,
}

/// A template of the gallery, reported or hidden.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Shared {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) author_guild_id: String,
    pub(super) hidden: bool,
    pub(super) reporter_ids: Vec<String>,
    pub(super) uses: i64,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub(super) struct Sites {
    pub(super) sites: Vec<Site>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Site {
    pub(super) id: String,
    pub(super) guild_id: String,
    pub(super) guild_name: Option<String>,
    pub(super) slug: String,
    published: bool,
    pub(super) suspended_at: Option<DateTime<Utc>>,
    pub(super) suspended_reason: Option<String>,
    #[serde(rename = "_count")]
    pub(super) count: Count,
}

impl Site {
    pub(super) fn is_online(&self) -> bool {
        self.published && self.suspended_at.is_none()
    }
}
