//! `/dashboard/{guild_id}/security/filters/servers`: what comes from other
//! servers, and the files, that the bot removes from the messages.
use std::collections::BTreeMap;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{
    answers::{blank, done, from_bot},
    filter_tabs::{FILTERS, filter_page, filter_tabs},
};
use crate::{
    common::response::Failure,
    entities::raid_protection_config,
    formulaires::security::{FileRule, ServerFilters},
    guild::{
        access::Own,
        raid_protection::{file_rules, settings},
    },
    pages::dashboard::{
        layout::page_frame,
        shared::{
            form_choices::{self, Choice},
            htmx_forms::{
                check_action, check_token, is_from_htmx, refused, save_in_row_of_server, saved,
            },
            measures::PageTab,
            member_visit::{OwnVisit, Visit, render_page},
            page_links::link_to,
            route_answers::read_answer,
            translated_texts::{Texts, text, text_with, texts},
        },
    },
};

const TEMPLATE: &str = "pages/dashboard/security/server_filters.html";
/// What is under the tabs of the page, which its forms bring back.
const PARTS: &str = "pages/dashboard/security/_server_filters.html";
const TAB: &str = "servers";
const MODULE: &str = "raid_protection";
/// The limit of the bot (`MAX_OTHER_SERVERS`).
const MOST_SERVERS: usize = 25;

/// The families of files, with their label: a text, or what is written the same
/// in every language.
const FILE_GROUPS: [(&str, &str); 6] = [
    ("EXECUTABLES", "sff_group_executables"),
    ("IMAGES", "sff_group_images"),
    ("VIDEOS", "sff_group_videos"),
    ("AUDIO", "Audio"),
    ("ARCHIVES", "sff_group_archives"),
    ("DOCUMENTS", "sff_group_documents"),
];

const TEXTS: &[&str] = &[
    "am_page_title",
    "am_toast_saved",
    "common_reason_no_permission",
    "common_save",
    "mp_module_off_title",
    "nav_modules",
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
    modules: String,
    tabs: Vec<PageTab>,
    /// This page, where its forms are sent.
    here: String,
    may_manage: bool,
    /// `None` when the settings can't be read.
    content: Option<Content>,
    text: Texts,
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
}

#[derive(Serialize)]
struct OtherServer {
    id: String,
    name: String,
    remove: String,
}

/// A family of files, as a box to tick.
#[derive(Serialize)]
struct Group {
    value: &'static str,
    label: String,
    extensions: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Rules {
    title: String,
    list: Vec<Rule>,
    has_room: bool,
    /// The families the new rule names.
    groups: Vec<Group>,
}

#[derive(Serialize)]
struct Rule {
    id: String,
    title: String,
    files: String,
}

/// A form refused, with its errors, or the one just saved.
#[derive(Default)]
struct Sent {
    filters: Option<(ServerFilters, Vec<String>)>,
    rule: Option<FileRule>,
}

pub async fn server_filters(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request, Sent::default()).await
}

/// `POST /security/filters/servers`
pub async fn save_filters(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    settings::check_write(&engine.db, &visit.member).await?;
    let row = settings::of_server(&engine.db, visit.guild_id()).await?;
    let (mut form, servers) = filters_form(&request, &row);
    save_in_row_of_server(form.forms_mut(), ServerFilters::NAME, visit.guild_id());
    let (form, is_saved) = match ValidationForm::try_form(form, &request).await {
        Ok(accepted) => match accepted.save(&engine.db).await {
            Ok(form) => (form, true),
            Err(form) => (form, false),
        },
        Err(form) => (form, false),
    };
    if is_saved {
        settings::written(&engine, &visit.member).await;
        if !is_from_htmx(&request.headers) {
            let page = filter_page(visit.guild_id(), TAB);
            return Ok(done(&request, Some("am_toast_saved"), &page).await);
        }
    }
    let sent = Sent {
        filters: Some((form, servers)),
        ..Default::default()
    };
    let shown = show(&engine, &visit, request, sent).await?;
    Ok(if is_saved { saved(shown) } else { shown })
}

/// `POST …/servers/listed`: a server more, from an invitation that the bot reads
/// on Discord.
pub async fn add_server(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    settings::check_write(&engine.db, &visit.member).await?;
    let added = match check_token(&request) {
        Ok(()) => {
            let sent = request.prisme.checked_data();
            let invite = sent.and_then(|sent| sent.get("invite"));
            visit
                .send_to_bot(
                    Method::POST,
                    "/raid-protection/other-servers",
                    &json!({ "invite": invite }),
                )
                .await
                .map(|_| ())
                .map_err(from_bot)
        }
        Err(why) => Err(why),
    };
    answer(&engine, &visit, request, added).await
}

/// `POST …/servers/file-rules`: what a channel or a category accepts.
pub async fn add_rule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    file_rules::check_write(&engine.db, &visit.member).await?;
    let mut form = request.form::<FileRule>(FileRule::NAME);
    form.offer(targets(&visit).await);
    let added = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.write(&engine, &visit.member).await,
        Err(form) => {
            let sent = Sent {
                rule: Some(form),
                ..Default::default()
            };
            return show(&engine, &visit, request, sent).await;
        }
    };
    answer(&engine, &visit, request, added).await
}

/// `POST …/servers/file-rules/{rule_id}/remove`
pub async fn remove_rule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let rule_id = request.get_path("rule_id").unwrap_or_default();
    let removed = match check_action(&request).await {
        Ok(()) => file_rules::remove(&engine, &visit.member, rule_id).await,
        Err(why) => Err(why),
    };
    answer(&engine, &visit, request, removed).await
}

/// What a button answers: the parts as they are now, or why it is refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<(), Failure>,
) -> Result<Response, Failure> {
    let page = filter_page(visit.guild_id(), TAB);
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if is_from_htmx(&request.headers) {
        return show(engine, visit, request, Sent::default()).await;
    }
    Ok(done(&request, None, &page).await)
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

/// The channels and the categories a rule can be for, as `(id, name)`.
async fn targets(visit: &Visit) -> Vec<(String, String)> {
    let targets = form_choices::categories_and_channels(visit).await;
    let targets = targets.unwrap_or_default().into_iter();
    targets.map(|Choice { id, name }| (id, name)).collect()
}

/// The page, or its parts for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    sent: Sent,
) -> Result<Response, Failure> {
    let (shell, row, rules, targets) = tokio::join!(
        page_frame::load(engine, &visit.member, FILTERS),
        settings::row(&engine.db, &visit.member),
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
            tags_page: filter_page(id, "tags"),
            server_count: count_of("sff_server_list", servers.len(), MOST_SERVERS),
            has_room: servers.len() < MOST_SERVERS,
            servers: servers.into_iter().map(OtherServer::of).collect(),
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
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        here: filter_page(id, TAB),
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        content,
        text: texts(TEXTS),
    };
    let is_parts = is_from_htmx(&request.headers) && page.content.is_some();
    let (template, shell) = if is_parts {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "filters", &page))
}

/// The families of files, ticked as in the field `name` of `form`.
fn groups(rules: &SavedRules, form: &Forms, name: &str) -> Vec<Group> {
    let ticked = form.fields()[name].value();
    FILE_GROUPS
        .iter()
        .map(|(value, label)| Group {
            value,
            label: written(label),
            extensions: rules
                .groups
                .get(*value)
                .map(|extensions| extensions.join(", "))
                .unwrap_or_default(),
            is_on: ticked.split(',').any(|ticked| ticked.trim() == *value),
        })
        .collect()
}

impl OtherServer {
    /// `entry`: `<id>|<name>`.
    fn of(entry: String) -> Self {
        let (id, name) = entry.split_once('|').unwrap_or((&entry, ""));
        let name = if name.is_empty() { id } else { name }.to_string();
        Self {
            remove: text_with("sff_remove_server", &[("name", &name)]),
            name,
            id: id.to_string(),
        }
    }
}

impl Rule {
    fn of(rule: SavedRule, targets: &[(String, String)]) -> Self {
        let target = targets
            .iter()
            .find(|(id, _)| *id == rule.target_id)
            .map_or(rule.target_id.as_str(), |(_, name)| name);
        let mode = text(if rule.mode == "WHITELIST" {
            "sff_whitelist_lower"
        } else {
            "sff_blacklist_lower"
        });
        let groups = rule.groups.iter().map(|group| {
            FILE_GROUPS
                .iter()
                .find(|(value, _)| value == group)
                .map_or_else(|| group.clone(), |(_, label)| written(label))
        });
        let files: Vec<String> = groups
            .chain(
                rule.extensions
                    .iter()
                    .map(|extension| format!(".{extension}")),
            )
            .collect();
        Self {
            title: format!("{target} · {mode}"),
            files: if files.is_empty() {
                text("sff_no_extension")
            } else {
                files.join(", ")
            },
            id: rule.id,
        }
    }
}

fn count_of(label: &str, count: usize, most: usize) -> String {
    text_with(
        label,
        &[("count", &count.to_string()), ("max", &most.to_string())],
    )
}

fn written(label: &str) -> String {
    if label.contains('_') {
        text(label)
    } else {
        label.to_string()
    }
}
