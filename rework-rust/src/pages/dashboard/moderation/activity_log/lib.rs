//! `/dashboard/{guild_id}/activity`: who changed what in the server's settings.
mod routes;

pub use routes::routes;
use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use page_journal_table::{Asked, Column, Entry, Journal, JournalTable, State};
use state_answer::read_state;
use tools::{
    forms::htmx_forms::is_from_htmx,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/activity_log.html";

const TEXTS: &[&str] = &["ctv_activity_log", "home_no_data"];

const PART: &str = "pages/dashboard/moderation/_activity_log_content.html";

/// The page of each module; a module that isn't here stays a text.
const MODULE_PAGES: &[(&str, &str)] = &[
    ("staff management", "/staff-management/members"),
    ("staff", "/staff-management/members"),
    ("économie", "/economy"),
    ("economy", "/economy"),
    ("sanctions", "/security/sanctions"),
    ("modération", "/security/sanctions"),
    ("moderation", "/security/sanctions"),
    ("clans", "/clans"),
    ("tickets", "/tickets"),
    ("invitations", "/invitations"),
    ("gestion des salons", "/channels-management"),
    ("salons", "/channels-management"),
    ("fun", "/fun"),
    ("raidprotection", "/security/anti-raid"),
    ("mcp", "/mcp-settings"),
    ("sauvegardes", "/backups"),
    ("réputation", "/reputation"),
    ("règlement", "/regulation"),
    ("actualités", "/news"),
    ("news", "/news"),
    ("suggestions", "/suggestions"),
    ("planificateur", "/schedules"),
    ("leveling", "/leveling"),
    ("leaderboard", "/leveling"),
    ("giveaways", "/giveaways"),
    ("vérification", "/security/accounts/verification"),
    ("modération des pseudos", "/security/filters/nicknames"),
    ("membres", "/members"),
    ("campagnes", "/campaigns"),
    ("automod", "/security/filters"),
    ("seasons", "/seasons"),
    ("prestige", "/prestige"),
    ("announcement", "/announcement"),
    ("drops", "/drops"),
    ("antispam", "/security/filters"),
];

static COLUMNS: [Column; 5] = [
    Column {
        key: "date",
        label: "act_col_timestamp",
        of: None,
    },
    Column {
        key: "user",
        label: "act_col_user",
        of: Some(|line| &line.author.name),
    },
    Column {
        key: "module",
        label: "act_col_module_source",
        of: Some(|line| &line.entry.module),
    },
    Column {
        key: "action",
        label: "act_col_action",
        of: Some(|line| &line.entry.action),
    },
    Column {
        key: "type",
        label: "act_col_type",
        of: Some(|line| &line.entry.event_type),
    },
];

static JOURNAL: Journal = Journal {
    path: "/activity",
    title: "ctv_activity_log",
    icon: "history",
    columns: &COLUMNS,
    // The other entries are Discord's own, on the Logs page.
    keeps: |entry: &Entry| !entry.is_of_discord(),
    module_pages: MODULE_PAGES,
    details: "act_col_details",
    search: "ctv_action_details_module_user",
    search_label: "act_search_label",
    reset: "act_reset_filters_sort",
    empty: "ctv_aucun_vnement_ne_correspond_vo",
    empty_hint: None,
    count: ("act_events_count", "filtered", "total"),
    totals: [
        ("act_stat_actions", "act_stat_config"),
        ("act_stat_modules", "act_stat_sources"),
        ("act_stat_users", "act_stat_unique"),
    ],
};

/// What `pages/dashboard/moderation/activity_log.html` shows.
#[derive(Serialize)]
struct ActivityLogPage {
    description: String,
    /// `None` when the bot doesn't answer.
    table: Option<JournalTable>,
    text: &'static Texts,
}

pub async fn activity_log(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked: Asked = request.query().unwrap_or_default();
    let (shell, state, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, JOURNAL.path),
        read_state::<State>(&visit),
        visit.timezone(&engine),
    );
    let (Some((shell, overview)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let guild = state
        .as_ref()
        .map_or(&overview.guild_name, |state| &state.guild_name);
    let page = ActivityLogPage {
        description: text_with("act_page_desc", &[("guildName", guild)]),
        table: state.map(|state| JOURNAL.table(state, asked, visit.guild_id(), &zone)),
        text: kept_texts(TEXTS),
    };
    let template = if is_from_htmx(&request.headers) {
        PART
    } else {
        TEMPLATE
    };
    Ok(render_page(request, template, Some(&shell), "log", &page))
}
