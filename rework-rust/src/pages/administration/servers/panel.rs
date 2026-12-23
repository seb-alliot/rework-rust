//! A server of the list opened beside it: its collections, what it stores, its
//! plan, and what an administrator does to it.
use runique::prelude::*;

use super::{
    answer::{Collection, Server},
    size,
};
use crate::pages::{
    administration::figures::{Fact, NOTHING, day, discord_image},
    dashboard::shared::{
        local_dates::{DatedText, LocalDate},
        translated_texts::{number, text, text_with},
    },
};

const NEVER_STARTED: &str = "NOT_STARTED";

#[derive(Serialize)]
pub struct Panel {
    id: String,
    name: String,
    icon: Option<String>,
    plan: String,
    plan_tone: &'static str,
    shard: String,
    about: DatedText,
    collections: [Job; 2],
    /// The step of a collection of everything, while it runs.
    stage: Option<String>,
    storage: [Fact; 3],
    setup: [Fact; 3],
    /// The end of its setup, or that it goes on.
    onboarding: DatedText,
    may_skip: bool,
    /// The questions asked before the writes.
    resync_question: String,
    template_question: String,
    skip_question: String,
    leave_question: String,
    left: String,
}

#[derive(Serialize)]
struct Job {
    name: String,
    status: String,
    tone: &'static str,
    detail: Option<String>,
    error: Option<String>,
}

impl Job {
    fn of(name: &str, status: Option<&str>, detail: Option<String>, error: Option<&str>) -> Self {
        let (label, tone) = match status.unwrap_or(NEVER_STARTED) {
            "IN_PROGRESS" => ("cns_job_running", "info"),
            "COMPLETED" => ("cns_job_done", "success"),
            "FAILED" => ("cns_job_failed", "danger"),
            _ => ("cns_job_never", "neutral"),
        };
        Self {
            name: text(name),
            status: text(label),
            tone,
            detail,
            error: error.map(str::to_string),
        }
    }
}

/// A question, then what a yes means.
fn question(title: &str, name: &str, about: String) -> String {
    format!("{}\n{about}", text_with(title, &[("name", name)]))
}

impl Panel {
    pub fn of(server: &Server) -> Self {
        let name = &server.name;
        let by = server.server_template_applied_by.clone();
        let by = by.unwrap_or_else(|| text("cns_template_by_admin"));
        let about = text_with("cns_panel_about", &[("n", &number(server.member_count))]);
        Self {
            id: server.id.clone(),
            name: name.clone(),
            icon: discord_image(server.icon.as_deref()),
            plan: text_with("cns_plan_named", &[("plan", server.plan_name())]),
            plan_tone: server.plan_tone(),
            shard: text_with("cns_shard_named", &[("n", &server.shard_id.to_string())]),
            about: DatedText::said(&about, day(server.joined_at.as_ref())),
            collections: collections(server.stats_config.as_ref()),
            stage: server.stage().map(text),
            storage: [
                Fact::said("cns_storage_images", size(server.assets_bytes)),
                Fact::said("cns_storage_backups", size(server.backups_bytes)),
                Fact::said("cns_storage_total", size(server.storage())),
            ],
            setup: [
                Fact::said("cns_plan", server.plan_name().to_string()),
                Fact::code(
                    "cns_code_used",
                    server
                        .activation_code
                        .clone()
                        .unwrap_or_else(|| NOTHING.to_string()),
                ),
                Fact::dated(
                    "cns_template",
                    match &server.server_template_applied_at {
                        Some(date) => day(Some(date)),
                        None => LocalDate::said(text("cns_template_never")),
                    },
                ),
            ],
            onboarding: match &server.onboarding_completed_at {
                Some(date) => DatedText::of("cns_onboarding_done", day(Some(date))),
                None => DatedText::alone(LocalDate::said(text("cns_job_running"))),
            },
            may_skip: server.onboarding_completed_at.is_none(),
            resync_question: question("cns_resync_title", name, text("cns_resync_desc")),
            template_question: question(
                "cns_template_title",
                name,
                text_with("cns_template_desc", &[("by", &by)]),
            ),
            skip_question: question("cns_skip_title", name, text("cns_skip_desc")),
            leave_question: question("cns_leave_title", name, text("cns_leave_desc")),
            left: text_with("asrv_bot_removed", &[("name", name)]),
        }
    }
}

fn collections(known: Option<&Collection>) -> [Job; 2] {
    let counted = |name: &str, count: Option<i64>| {
        count.map(|count| text_with(name, &[("n", &number(count))]))
    };
    [
        Job::of(
            "cns_members",
            known.and_then(|known| known.member_scrape_status.as_deref()),
            counted(
                "cns_job_members",
                known.and_then(|known| known.member_scraped_count),
            ),
            known.and_then(|known| known.member_scrape_error.as_deref()),
        ),
        Job::of(
            "cns_job_history",
            known.and_then(|known| known.historical_scrape_status.as_deref()),
            counted(
                "cns_job_messages",
                known.and_then(|known| known.historical_scraped_messages),
            ),
            known.and_then(|known| known.historical_scrape_error.as_deref()),
        ),
    ]
}
