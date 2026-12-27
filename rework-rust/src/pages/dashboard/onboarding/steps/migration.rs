//! What another bot left on a server already in place. Two steps share it, so that the
//! server is read once: the bots that are there, then what can be taken over.
use runique::prelude::*;

use crate::{ADDRESS, screen_frame::Frame};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use page_bot_migration::{Plan, ShownPlan, shown_plan};
use tools::{
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/migration.html";

const TEXTS: &[&str] = &[
    "mig_info_only",
    "mig_unavailable",
    "mig_unavailable_desc",
    "obx_continue",
    "obx_mb_none",
    "obx_rcv_server",
    "obx_rcv_user",
    "obx_skip",
    "onb_findings_items",
    "onb_migration_apply",
    "onb_migration_bots_covers",
    "onb_migration_bots_lead",
    "onb_migration_bots_none_lead",
    "onb_migration_bots_none_title",
    "onb_migration_bots_title",
    "onb_migration_findings_lead",
    "onb_migration_findings_none",
    "onb_migration_findings_title",
    "onb_migration_manual_hint",
    "onb_migration_manual_title",
    "onb_migration_resuming",
];

/// What `steps/migration.js` says.
const SAID: &[&str] = &["onb_migration_apply_failed"];

#[derive(Serialize)]
struct MigrationScreen {
    address: String,
    bots_frame: Frame,
    findings_frame: Frame,
    /// `None` when the server couldn't be read: it doesn't stop the setup.
    plan: Option<ShownPlan>,
    said: &'static Texts,
    text: &'static Texts,
}

pub async fn show_migration(visit: Visit) -> Result<Response, Failure> {
    let screen = MigrationScreen {
        address: link_to(visit.guild_id(), ADDRESS),
        bots_frame: Frame::of("migration-bots"),
        findings_frame: Frame::of("migration-findings"),
        plan: visit
            .ask_bot_to_work::<Plan>("/migration")
            .await
            .map(shown_plan),
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}
