//! `/dashboard/{guild_id}/security/filters/servers`: what comes from other
//! servers, and the files, that the bot removes from the messages.
use std::collections::BTreeMap;

use runique::prelude::*;

use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, Select, SelectOption},
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/server_filters.html";
/// The page of the menu, which these filters are a tab of.
const FILTERS: &str = "/security/filters";
const TAB: &str = "servers";
const MODULE: &str = "raid_protection";
/// The limit of the bot (`MAX_OTHER_SERVERS`).
const MOST_SERVERS: usize = 25;

/// The first is at the address of the filters themselves.
const TABS: [(&str, &str, &str); 10] = [
    ("", "am_tab_bot_filters", "shield-alert"),
    ("discord", "am_tab_discord_filters", "shield"),
    ("security", "am_tab_security", "lock"),
    ("behavioral", "am_tab_behavioral", "activity"),
    (TAB, "am_tab_servers", "globe"),
    ("emojis", "am_tab_emojis", "smile"),
    ("exceptions", "am_tab_exceptions", "filter"),
    ("simulator", "sim_tab_label", "history"),
    ("nicknames", "nav_nicknames", "user"),
    ("tags", "tam_tab", "tag"),
];

/// The values the bot takes, with their label: a text, or what is written the
/// same in every language.
type Labels = &'static [(&'static str, &'static str)];

const SERVER_MODES: Labels = &[
    ("OFF", "common_disabled"),
    ("BLACKLIST", "sff_mode_blacklist"),
    ("WHITELIST", "sff_mode_whitelist"),
];
const FILE_MODES: Labels = &[
    ("OFF", "common_disabled"),
    ("BLACKLIST", "sff_file_mode_blacklist"),
    ("WHITELIST", "sff_file_mode_whitelist"),
];
const RULE_MODES: Labels = &[
    ("BLACKLIST", "sff_blacklist"),
    ("WHITELIST", "sff_whitelist"),
];
const FRIEND_INVITES: Labels = &[
    ("FOLLOW", "sff_follow_list"),
    ("ALLOW", "sff_always_allowed"),
    ("BLOCK", "sff_always_deleted"),
];
const SANCTIONS: Labels = &[
    ("DELETE", "sff_sanction_delete"),
    ("WARN", "arx_sanction_warn"),
    ("TIMEOUT", "Timeout"),
    ("JAIL", "arx_jail_title"),
    ("KICK", "arx_sanction_kick"),
    ("BAN", "arx_sanction_ban"),
];
const DURATIONS: Labels = &[
    ("10", "10 minutes"),
    ("60", "arx_duration_1h"),
    ("1440", "arx_duration_1d"),
    ("10080", "arx_duration_7d"),
];
const FILE_GROUPS: Labels = &[
    ("EXECUTABLES", "sff_group_executables"),
    ("IMAGES", "sff_group_images"),
    ("VIDEOS", "sff_group_videos"),
    ("AUDIO", "Audio"),
    ("ARCHIVES", "sff_group_archives"),
    ("DOCUMENTS", "sff_group_documents"),
];

const TEXTS: &[&str] = &[
    "am_page_title",
    "common_reason_no_permission",
    "common_save",
    "mp_module_off_title",
    "nav_modules",
    "sff_add",
    "sff_choose",
    "sff_disguised",
    "sff_disguised_help",
    "sff_extra_ext",
    "sff_extra_ext_ph",
    "sff_files_desc",
    "sff_files_title",
    "sff_forwards_help",
    "sff_invite_ph",
    "sff_invites_help",
    "sff_load_error",
    "sff_no_jail",
    "sff_page_desc",
    "sff_remove_rule",
    "sff_sanction_hint",
    "sff_server_list_empty",
    "sff_server_rule_help",
    "sff_servers_desc",
    "sff_servers_title",
    "sff_tags_help",
    "sff_target",
    "sff_whitelist_empty",
    "tam_sff_hint",
    "tam_tab",
];

/// `/raid-protection`, of which this page reads the filters.
#[derive(Deserialize)]
struct Answer {
    config: Settings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    other_invites_mode: String,
    other_friend_invites: String,
    other_forwards_mode: String,
    other_tags_mode: String,
    /// `<id>|<name>` each.
    other_servers: Vec<String>,
    other_sanction: String,
    other_duration_min: Option<i64>,
    file_filter_mode: String,
    file_groups: Vec<String>,
    file_extensions: Vec<String>,
    file_reject_corrupted: bool,
    file_sanction: String,
    file_duration_min: Option<i64>,
    jail_role_id: Option<String>,
}

/// `/raid-protection/file-rules`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileRules {
    rules: Vec<FileRule>,
    groups: BTreeMap<String, Vec<String>>,
    max_rules: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileRule {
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
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    may_manage: bool,
    invites: Select,
    friend_invites: Select,
    forwards: Select,
    tags: Select,
    has_jail: bool,
    tags_page: String,
    servers: Vec<OtherServer>,
    server_count: String,
    has_room: bool,
    server_sanction: Sanction,
    files: Select,
    groups: Vec<Group>,
    extensions: String,
    rejects_disguised: bool,
    file_sanction: Sanction,
    rules: Rules,
}

#[derive(Serialize)]
struct OtherServer {
    entry: String,
    name: String,
    remove: String,
}

#[derive(Serialize)]
struct Sanction {
    kind: Select,
    duration: Select,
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
    mode: Select,
    targets: Vec<Choice>,
}

#[derive(Serialize)]
struct Rule {
    id: String,
    title: String,
    files: String,
}

pub async fn server_filters(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (shell, answer, rules, targets) = tokio::join!(
        page_frame::load(&engine, &visit.member, FILTERS),
        visit.ask_bot::<Answer>("/raid-protection"),
        visit.ask_bot::<FileRules>("/raid-protection/file-rules"),
        form_choices::categories_and_channels(&visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let tab_path = |tab: &str| match tab {
        "" => FILTERS.to_string(),
        tab => format!("{FILTERS}/{tab}"),
    };
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let page = FiltersPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: TABS
            .into_iter()
            .map(|(tab, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, &tab_path(tab)),
                active: tab == TAB,
            })
            .collect(),
        content: answer.zip(rules).map(|(answer, rules)| Content {
            may_manage,
            tags_page: link_to(id, &tab_path("tags")),
            ..Content::of(answer.config, rules, targets.unwrap_or_default())
        }),
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "filters", &page).await)
}

impl Content {
    fn of(settings: Settings, rules: FileRules, targets: Vec<Choice>) -> Self {
        let mode = |name, label, picked: &str| select(name, label, SERVER_MODES, picked);
        let servers = settings.other_servers;
        Self {
            may_manage: false,
            tags_page: String::new(),
            invites: mode(
                "otherInvitesMode",
                "sff_invites",
                &settings.other_invites_mode,
            ),
            friend_invites: select(
                "otherFriendInvites",
                "sff_friend_invites",
                FRIEND_INVITES,
                &settings.other_friend_invites,
            ),
            forwards: mode(
                "otherForwardsMode",
                "sff_forwards",
                &settings.other_forwards_mode,
            ),
            tags: mode("otherTagsMode", "sff_tags", &settings.other_tags_mode),
            has_jail: settings.jail_role_id.is_some(),
            server_count: count_of("sff_server_list", servers.len(), MOST_SERVERS),
            has_room: servers.len() < MOST_SERVERS,
            servers: servers.into_iter().map(OtherServer::of).collect(),
            server_sanction: Sanction {
                kind: select(
                    "otherSanction",
                    "sff_sanction",
                    SANCTIONS,
                    &settings.other_sanction,
                ),
                duration: duration("otherDurationMin", settings.other_duration_min),
            },
            files: select(
                "fileFilterMode",
                "sff_server_rule",
                FILE_MODES,
                &settings.file_filter_mode,
            ),
            groups: FILE_GROUPS
                .iter()
                .map(|(value, label)| Group {
                    value,
                    label: written(label),
                    extensions: rules
                        .groups
                        .get(*value)
                        .map(|extensions| extensions.join(", "))
                        .unwrap_or_default(),
                    is_on: settings.file_groups.iter().any(|group| group == value),
                })
                .collect(),
            extensions: settings.file_extensions.join(", "),
            rejects_disguised: settings.file_reject_corrupted,
            file_sanction: Sanction {
                kind: select(
                    "fileSanction",
                    "sff_sanction",
                    SANCTIONS,
                    &settings.file_sanction,
                ),
                duration: duration("fileDurationMin", settings.file_duration_min),
            },
            rules: Rules::of(rules, targets),
        }
    }
}

impl OtherServer {
    fn of(entry: String) -> Self {
        let (id, name) = entry.split_once('|').unwrap_or((&entry, ""));
        let name = if name.is_empty() { id } else { name }.to_string();
        Self {
            remove: text_with("sff_remove_server", &[("name", &name)]),
            name,
            entry,
        }
    }
}

impl Rules {
    fn of(answer: FileRules, targets: Vec<Choice>) -> Self {
        let count = answer.rules.len();
        Self {
            title: count_of("sff_rules", count, answer.max_rules),
            has_room: count < answer.max_rules,
            list: answer
                .rules
                .into_iter()
                .map(|rule| Rule::of(rule, &targets))
                .collect(),
            mode: select("mode", "sff_mode", RULE_MODES, "BLACKLIST"),
            targets,
        }
    }
}

impl Rule {
    fn of(rule: FileRule, targets: &[Choice]) -> Self {
        let target = targets
            .iter()
            .find(|target| target.id == rule.target_id)
            .map_or(rule.target_id.as_str(), |target| &target.name);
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

fn select(name: &'static str, label: &str, values: Labels, picked: &str) -> Select {
    Select {
        name,
        label: text(label),
        options: values
            .iter()
            .map(|(value, label)| SelectOption {
                value: value.to_owned().to_string(),
                label: written(label),
                picked: *value == picked,
            })
            .collect(),
    }
}

/// A saved duration that isn't offered stays the picked one: saving another
/// setting would change it.
fn duration(name: &'static str, minutes: Option<i64>) -> Select {
    let picked = minutes.map(|minutes| minutes.to_string());
    let mut select = select(
        name,
        "arx_vision_duration",
        DURATIONS,
        picked.as_deref().unwrap_or_default(),
    );
    if !select.options.iter().any(|option| option.picked) {
        select.options.insert(
            0,
            SelectOption {
                label: picked
                    .as_ref()
                    .map_or_else(|| "-".to_string(), |minutes| format!("{minutes} minutes")),
                value: picked.unwrap_or_default(),
                picked: true,
            },
        );
    }
    select
}

fn written(label: &str) -> String {
    if label.contains('_') {
        text(label)
    } else {
        label.to_string()
    }
}
