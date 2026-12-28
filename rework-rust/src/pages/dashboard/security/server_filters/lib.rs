//! `/dashboard/{guild_id}/security/filters/servers`: what comes from other
//! servers, and the files, that the bot removes from the messages.
mod routes;
mod rules;
mod writes;

use std::collections::BTreeMap;

use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    security::{
        answers::blank,
        filter_tabs::{FILTERS, filter_page, filter_tabs},
    },
    visit::member_visit::{Visit, render_page},
};
use entities_protection::raid_protection_config;
use forms_file_filters::{FileRule, ServerFilters};
use guild_core::access::Own;
use guild_raid_protection::{content::file_rules, settings};
use rules::{Group, OtherServer, Rule, Rules, count_of, groups, targets};
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    forms::htmx_places::page_again,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};
use writes::{Sent, add_rule, add_server, remove_rule, save_filters};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/server_filters.html";

/// What is under the tabs of the page, which its forms bring back.
const PARTS: &str = "pages/dashboard/security/_server_filters.html";

const TAB: &str = "servers";

const MODULE: &str = "raid_protection";

/// The limit of the bot (`MAX_OTHER_SERVERS`).
const MOST_SERVERS: usize = 25;

const TEXTS: &[&str] = &[
    "am_page_title",
    "am_toast_saved",
    "common_reason_no_permission",
    "common_save",
    "dfb_activate",
    "dfb_desc",
    "sff_add",
    "sff_disguised",
    "sff_disguised_help",
    "sff_files_desc",
    "sff_files_title",
    "sff_forwards",
    "sff_forwards_help",
    "sff_invite_ph",
    "sff_invites",
    "sff_invites_help",
    "sff_load_error",
    "sff_mode",
    "sff_no_jail",
    "sff_page_desc",
    "sff_remove_rule",
    "sff_sanction",
    "sff_sanction_hint",
    "sff_server_list_empty",
    "sff_server_rule",
    "sff_server_rule_help",
    "sff_servers_desc",
    "sff_servers_title",
    "sff_tags",
    "sff_tags_help",
    "sff_target",
    "sff_whitelist_empty",
    "tam_sff_hint",
    "tam_tab",
];

/// The rules of the channels, as `file_rules::read` gives them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedRules {
    rules: Vec<SavedRule>,
    groups: BTreeMap<String, Vec<String>>,
    max_rules: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedRule {
    id: String,
    target_id: String,
    mode: String,
    groups: Vec<String>,
    extensions: Vec<String>,
}

/// What `pages/dashboard/security/server_filters.html` shows.
#[derive(Serialize)]
struct FiltersPage {
    is_off: bool,
    module: PageModule,
    tabs: Vec<PageTab>,
    /// This page, where its forms are sent.
    here: String,
    may_manage: bool,
    /// `None` when the settings can't be read.
    content: Option<Content>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content {
    has_jail: bool,
    tags_page: String,
    servers: Vec<OtherServer>,
    server_count: String,
    has_room: bool,
    groups: Vec<Group>,
    rules: Rules,
    /// The filters that are off, which the foot of the page offers to turn on.
    filters_off: Vec<FilterOff>,
}

#[derive(Serialize)]
struct FilterOff {
    turned_on: &'static str,
    title: String,
}

impl FilterOff {
    fn all_in(row: &raid_protection_config::Model) -> Vec<Self> {
        let modes = [
            &row.other_invites_mode,
            &row.other_forwards_mode,
            &row.other_tags_mode,
        ];
        let servers_off = modes.into_iter().all(|mode| mode == "OFF");
        let files_off = row.file_filter_mode == "OFF";
        [
            (servers_off, ServerFilters::OF_SERVERS, "dfb_name_other"),
            (files_off, ServerFilters::OF_FILES, "dfb_name_files"),
        ]
        .into_iter()
        .filter(|(is_off, ..)| *is_off)
        .map(|(_, turned_on, name)| Self {
            turned_on,
            title: text_with("dfb_title", &[("name", &text(name))]),
        })
        .collect()
    }
}

pub async fn server_filters(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request, Sent::default()).await
}

/// The form of the settings as it was sent, or else as saved, and the servers it
/// lists.
fn filters_form(
    request: &Page,
    row: &raid_protection_config::Model,
) -> (ServerFilters, Vec<String>) {
    let mut form = ServerFilters::from_model(request, ServerFilters::NAME, row);
    let servers = form.complete(row);
    (form, servers)
}

/// The page, or its parts for htmx.
fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    sent: Sent,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let (shell, row, rules, targets) = tokio::join!(
            page_frame::load_asked(engine, &visit.member, FILTERS, &request.headers),
            settings::settings_of_server(&engine.db, &visit.member),
            read_answer::<SavedRules>(file_rules::read(visit.engine(), Own(visit.member.clone()))),
            targets(visit),
        );
        let Some((shell, state)) = shell? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let id = visit.guild_id();
        let content = row.ok().zip(rules).map(|(row, rules)| {
            let (form, servers) = sent.filters.unwrap_or_else(|| filters_form(&request, &row));
            let mut rule = sent
                .rule
                .unwrap_or_else(|| blank::<FileRule>(&request, FileRule::NAME));
            rule.offer(targets.clone());
            let content = Content {
                has_jail: row.jail_role_id.is_some(),
                filters_off: FilterOff::all_in(&row),
                tags_page: filter_page(id, "tags"),
                server_count: count_of("sff_server_list", servers.len(), MOST_SERVERS),
                has_room: servers.len() < MOST_SERVERS,
                servers: servers.iter().map(|entry| OtherServer::of(entry)).collect(),
                groups: groups(&rules, form.forms(), ServerFilters::GROUPS),
                rules: Rules {
                    title: count_of("sff_rules", rules.rules.len(), rules.max_rules),
                    has_room: rules.rules.len() < rules.max_rules,
                    groups: groups(&rules, rule.forms(), FileRule::GROUPS),
                    list: rules
                        .rules
                        .into_iter()
                        .map(|rule| Rule::of(rule, &targets))
                        .collect(),
                },
            };
            request.context.insert("filters_form", &form);
            request.context.insert("new_rule", &rule);
            content
        });
        let page = FiltersPage {
            is_off: state.is_off(MODULE),
            module: PageModule::of(&state, id, MODULE, FILTERS),
            tabs: filter_tabs(id, TAB),
            here: filter_page(id, TAB),
            may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
            content,
            text: kept_texts(TEXTS),
        };
        if shell.is_none() && page.content.is_none() {
            // The whole page says what can't be read.
            return Ok(page_again());
        }
        let template = if shell.is_some() { TEMPLATE } else { PARTS };
        Ok(render_page(
            request,
            template,
            shell.as_ref(),
            "filters",
            &page,
        ))
    })
}
