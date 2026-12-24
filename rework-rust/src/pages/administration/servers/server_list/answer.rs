//! What the bot answers of the servers it is on.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::{number, text_with};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Servers {
    pub guilds: Vec<Server>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stats {
    pub user_count: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Server {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub member_count: i64,
    pub joined_at: Option<DateTime<Utc>>,
    pub activation_code: Option<String>,
    pub plan: Option<String>,
    pub server_template_applied_at: Option<DateTime<Utc>>,
    pub server_template_applied_by: Option<String>,
    pub onboarding_completed_at: Option<DateTime<Utc>>,
    pub stats_config: Option<Collection>,
    pub shard_id: i64,
    pub assets_bytes: f64,
    pub backups_bytes: f64,
}

/// How far the bot is in collecting the members and the messages of a server.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Collection {
    pub historical_scrape_status: Option<String>,
    pub historical_scraped_messages: Option<i64>,
    pub historical_scrape_error: Option<String>,
    historical_scrape_progress: Option<HistoryProgress>,
    pub member_scrape_status: Option<String>,
    pub member_scraped_count: Option<i64>,
    pub member_scrape_error: Option<String>,
    member_scrape_progress: Option<MembersProgress>,
    full_sync_status: Option<String>,
    full_sync_stage: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct HistoryProgress {
    scraped_channels_count: i64,
    total_channels_count: i64,
    scraped_messages_count: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct MembersProgress {
    scraped_count: i64,
    total_count: i64,
}

const RUNNING: &str = "IN_PROGRESS";
const FAILED: &str = "FAILED";
const FREE_PLAN: &str = "FREE";

/// A bar under the name of what is collected.
#[derive(Serialize)]
pub struct Progress {
    label: String,
    percent: i64,
}

impl Progress {
    fn new(label: String, done: i64, total: i64) -> Self {
        Self {
            label,
            percent: if total > 0 {
                let percent = done as f64 / total as f64 * 100.0;
                (percent.round() as i64).min(100)
            } else {
                0
            },
        }
    }
}

impl Server {
    /// `FREE` when the bot doesn't know it.
    pub fn plan_name(&self) -> &str {
        self.plan.as_deref().unwrap_or(FREE_PLAN)
    }

    /// The tone of its badge.
    pub fn plan_tone(&self) -> &'static str {
        match self.plan_name() {
            "CUSTOM" => "warning",
            "ULTIMATE" | "PRO" => "primary",
            "PLUS" => "info",
            _ => "neutral",
        }
    }

    /// Its files and its backups, in bytes.
    pub fn storage(&self) -> f64 {
        self.assets_bytes + self.backups_bytes
    }

    pub fn is_collecting(&self) -> bool {
        self.has_collection_at(RUNNING)
    }

    pub fn has_failed(&self) -> bool {
        self.has_collection_at(FAILED)
    }

    fn has_collection_at(&self, status: &str) -> bool {
        self.stats_config.as_ref().is_some_and(|collection| {
            [
                &collection.full_sync_status,
                &collection.historical_scrape_status,
                &collection.member_scrape_status,
            ]
            .into_iter()
            .any(|known| known.as_deref() == Some(status))
        })
    }

    /// The members come first, then the messages.
    pub fn progress(&self) -> Option<Progress> {
        let collection = self.stats_config.as_ref()?;
        if collection.member_scrape_status.as_deref() == Some(RUNNING)
            && let Some(members) = &collection.member_scrape_progress
        {
            let label = text_with(
                "cns_progress_members",
                &[
                    ("done", &number(members.scraped_count)),
                    ("total", &number(members.total_count)),
                ],
            );
            return Some(Progress::new(
                label,
                members.scraped_count,
                members.total_count,
            ));
        }
        let history = collection.historical_scrape_progress.as_ref()?;
        (collection.historical_scrape_status.as_deref() == Some(RUNNING)).then(|| {
            let label = text_with(
                "cns_progress_history",
                &[
                    ("done", &number(history.scraped_channels_count)),
                    ("total", &number(history.total_channels_count)),
                    ("messages", &number(history.scraped_messages_count)),
                ],
            );
            Progress::new(
                label,
                history.scraped_channels_count,
                history.total_channels_count,
            )
        })
    }

    /// The text of the step of a collection of everything, while it runs.
    pub fn stage(&self) -> Option<&'static str> {
        let collection = self.stats_config.as_ref()?;
        (collection.full_sync_status.as_deref() == Some(RUNNING)).then(|| {
            if collection.full_sync_stage.as_deref() == Some("MEMBERS") {
                "cns_stage_members"
            } else {
                "cns_stage_history"
            }
        })
    }
}
