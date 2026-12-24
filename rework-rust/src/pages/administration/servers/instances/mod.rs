//! `/admin/instances`: the bots others host themselves, which report to Kotbo,
//! as `admin/Instances.svelte`. One can be cut off from here, or let back in.
mod bot_answers;
mod page_content;

use runique::prelude::*;

use crate::layout::{console::Console, visit::Visit};
use bot_answers::Answer;
use kotbo_administration::servers::self_hosted;
use page_channels_management::choice_cards::Described;
use page_content::InstancesPage;
use pages_core::dashboard::shared::{
    answers::route_answers::read_long_answer_or_say, writing::translated_texts::text,
};

const TEMPLATE: &str = "pages/administration/instances.html";

const PATH: &str = "/admin/instances";

const API: &str = "/api/admin/instances";

const ONLINE: &str = "online";

/// What a ban does to a bot, the first one picked at first.
const MODES: [Described; 2] = [
    (
        "DISABLE_FEATURES",
        "cns_inst_mode_disable",
        &["cns_inst_mode_disable_desc"],
    ),
    (
        "SHUTDOWN",
        "cns_inst_mode_shutdown",
        &["cns_inst_mode_shutdown_desc"],
    ),
];

const TEXTS: &[&str] = &[
    "cns_actions",
    "cns_col_members",
    "cns_col_state",
    "cns_inst_about",
    "cns_inst_about_title",
    "cns_inst_active",
    "cns_inst_ban",
    "cns_inst_bot",
    "cns_inst_failed",
    "cns_inst_figures",
    "cns_inst_last_ping",
    "cns_inst_mode_disable",
    "cns_inst_mode_label",
    "cns_inst_mode_shutdown",
    "cns_inst_none",
    "cns_inst_none_desc",
    "cns_inst_none_found",
    "cns_inst_none_found_desc",
    "cns_inst_official",
    "cns_inst_official_warning",
    "cns_inst_official_warning_title",
    "cns_inst_online",
    "cns_inst_orphans",
    "cns_inst_orphans_desc",
    "cns_inst_reason",
    "cns_inst_reason_hint",
    "cns_inst_reason_ph",
    "cns_inst_silent",
    "cns_inst_unban",
    "cns_inst_version",
    "cns_refresh",
    "cns_retry",
    "cns_space_servers",
    "common_close",
    "d7_cancel",
];

pub async fn instances(visit: Visit) -> Response {
    let answer = self_hosted::read(visit.engine(), visit.admin());
    let answer = read_long_answer_or_say::<Answer>(answer).await;
    let console = Console::of(&visit.session, PATH).described(text("cns_inst_desc"));
    let page = InstancesPage::of(answer);
    visit.show(TEMPLATE, &console, "instances", &page).await
}
