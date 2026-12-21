//! `/dashboard/{guild_id}/activity`: who changed what in the server's settings.
mod details;

use std::collections::BTreeSet;

use chrono_tz::Tz;
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use self::details::{Author, Details, Names};
use super::{
    link_to,
    pickers::{Select, SelectOption},
    shell, svelte_page,
    texts::{Texts, day, number, text, text_with, texts},
    visit::Visit,
};
use crate::common::{format::name_sort_key, response::Failure};

const TEMPLATE: &str = "pages/dashboard/activity_log.html";
const PATH: &str = "/activity";
/// What the bot writes for what it did by itself.
const AUTOMATIC: &str = "Automatique";

const TEXTS: &[&str] = &[
    "act_col_details",
    "act_reset_filters_sort",
    "act_search_label",
    "ctv_action_details_module_user",
    "ctv_activity_log",
    "ctv_aucun_vnement_ne_correspond_vo",
    "home_no_data",
];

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

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    q: String,
    user: String,
    module: String,
    action: String,
    #[serde(rename = "type")]
    kind: String,
    sort: String,
    order: String,
}

/// `/state`, of which this page reads the journal and the names it mentions.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    guild_name: String,
    audit_trail: Vec<Entry>,
    discord_channels: Vec<Named>,
    discord_roles: Vec<Named>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    user: String,
    action: String,
    module: String,
    event_type: String,
    source: Option<String>,
    details: String,
    date_iso: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Named {
    id: String,
    name: String,
}

/// A column to filter and sort by.
struct Column {
    key: &'static str,
    label: &'static str,
    /// `None` for the date, which isn't filtered.
    of: Option<fn(&Entry) -> &str>,
}

static COLUMNS: [Column; 5] = [
    Column {
        key: "date",
        label: "act_col_timestamp",
        of: None,
    },
    Column {
        key: "user",
        label: "act_col_user",
        of: Some(|entry| &entry.user),
    },
    Column {
        key: "module",
        label: "act_col_module_source",
        of: Some(|entry| &entry.module),
    },
    Column {
        key: "action",
        label: "act_col_action",
        of: Some(|entry| &entry.action),
    },
    Column {
        key: "type",
        label: "act_col_type",
        of: Some(|entry| &entry.event_type),
    },
];

/// What `pages/dashboard/activity_log.html` shows.
#[derive(Serialize)]
struct ActivityLogPage {
    description: String,
    query: String,
    sort: String,
    order: &'static str,
    /// The address without any filter, when there is one.
    reset: Option<String>,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    selects: Vec<Select>,
    count: String,
    columns: Vec<Heading>,
    rows: Vec<Row>,
    totals: Vec<Total>,
}

#[derive(Serialize)]
struct Heading {
    label: String,
    href: String,
    /// `ascending`, `descending` or `none`, as `aria-sort` takes them.
    sorted: &'static str,
}

#[derive(Serialize)]
struct Row {
    time: String,
    date: String,
    user: String,
    /// The member's file.
    file: Option<String>,
    module: String,
    module_page: Option<String>,
    action: String,
    details: Details,
    kind: String,
    is_automatic: bool,
}

#[derive(Serialize)]
struct Total {
    label: String,
    value: String,
    note: String,
}

pub async fn activity_log(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, state, zone) = tokio::join!(
        shell::load(&engine, &visit.member, PATH),
        visit.ask_bot::<State>("/state"),
        visit.timezone(&engine),
    );
    let (Some((shell, overview)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let guild = state
        .as_ref()
        .map_or(&overview.guild_name, |state| &state.guild_name);
    let page = ActivityLogPage {
        description: text_with("act_page_desc", &[("guildName", guild)]),
        content: state.map(|state| Content::of(state, &asked, id, &zone)),
        reset: (!asked.is_plain()).then(|| link_to(id, PATH)),
        sort: asked.column().key.to_string(),
        order: asked.order(),
        query: asked.q,
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "log", &page).await)
}

impl Asked {
    /// The latest first, when nothing is asked.
    fn column(&self) -> &'static Column {
        COLUMNS
            .iter()
            .find(|column| column.key == self.sort)
            .unwrap_or(&COLUMNS[0])
    }

    fn order(&self) -> &'static str {
        match (self.order.as_str(), self.column().key) {
            ("asc", _) => "asc",
            ("desc", _) | (_, "date") => "desc",
            _ => "asc",
        }
    }

    /// The value the column `key` is filtered by, empty for none.
    fn filter(&self, key: &str) -> &str {
        match key {
            "user" => &self.user,
            "module" => &self.module,
            "action" => &self.action,
            "type" => &self.kind,
            _ => "",
        }
    }

    fn is_plain(&self) -> bool {
        self.q.is_empty()
            && COLUMNS
                .iter()
                .all(|column| self.filter(column.key).is_empty())
            && self.column().key == "date"
            && self.order() == "desc"
    }

    fn accepts(&self, entry: &Entry) -> bool {
        let searched = self.q.trim().to_lowercase();
        let is_found = [&entry.action, &entry.details, &entry.module, &entry.user]
            .into_iter()
            .any(|text| text.to_lowercase().contains(&searched));
        is_found
            && COLUMNS.iter().all(|column| {
                let wanted = self.filter(column.key);
                wanted.is_empty() || column.of.is_none_or(|of| of(entry) == wanted)
            })
    }

    /// The same filters, sorted by `column`; the other way round when it
    /// already is.
    fn sorted_by(&self, column: &Column, guild_id: &str) -> String {
        let is_current = self.column().key == column.key;
        let order = if is_current && self.order() == "asc" {
            "desc"
        } else {
            "asc"
        };
        let mut address = format!(
            "{}?sort={}&order={order}",
            link_to(guild_id, PATH),
            column.key
        );
        let filters = COLUMNS
            .iter()
            .map(|column| (column.key, self.filter(column.key)));
        for (key, value) in filters.chain([("q", self.q.as_str())]) {
            if !value.is_empty() {
                address.push_str(&format!("&{key}={}", urlencoding::encode(value)));
            }
        }
        address
    }
}

impl Content {
    fn of(state: State, asked: &Asked, guild_id: &str, zone: &Tz) -> Self {
        let names = Names {
            guild_id: guild_id.to_string(),
            channels: by_id(state.discord_channels),
            roles: by_id(state.discord_roles),
        };
        // The other entries are Discord's own, on the Logs page.
        let entries: Vec<Entry> = state
            .audit_trail
            .into_iter()
            .filter(|entry| entry.source.as_deref() != Some("discord"))
            .collect();
        let mut shown: Vec<&Entry> = entries
            .iter()
            .filter(|entry| asked.accepts(entry))
            .collect();
        match asked.column().of {
            Some(of) => shown.sort_by_cached_key(|entry| name_sort_key(of(entry))),
            None => shown.sort_by_key(|entry| entry.date_iso),
        }
        if asked.order() == "desc" {
            shown.reverse();
        }
        Self {
            selects: COLUMNS
                .iter()
                .filter_map(|column| Some(select_of(column, column.of?, &entries, asked)))
                .collect(),
            count: text_with(
                "act_events_count",
                &[
                    ("filtered", &count(shown.len())),
                    ("total", &count(entries.len())),
                ],
            ),
            columns: COLUMNS
                .iter()
                .map(|column| Heading {
                    label: text(column.label),
                    href: asked.sorted_by(column, guild_id),
                    sorted: match asked.order() {
                        _ if column.key != asked.column().key => "none",
                        "asc" => "ascending",
                        _ => "descending",
                    },
                })
                .collect(),
            rows: shown
                .into_iter()
                .map(|entry| Row::of(entry, &names, zone))
                .collect(),
            totals: totals_of(&entries),
        }
    }
}

fn by_id(named: Vec<Named>) -> HashMap<String, String> {
    named
        .into_iter()
        .map(|named| (named.id, named.name))
        .collect()
}

fn count(entries: usize) -> String {
    number(i64::try_from(entries).unwrap_or(i64::MAX))
}

/// The values of a column, each once.
fn values_of<'a>(entries: &'a [Entry], of: fn(&Entry) -> &str) -> BTreeSet<&'a str> {
    entries.iter().map(of).collect()
}

fn select_of(column: &Column, of: fn(&Entry) -> &str, entries: &[Entry], asked: &Asked) -> Select {
    let picked = asked.filter(column.key);
    let label = text(column.label);
    let mut values: Vec<&str> = values_of(entries, of).into_iter().collect();
    values.sort_by_cached_key(|value| name_sort_key(value));
    let everything = SelectOption {
        value: String::new(),
        label: format!("{label} : {}", text("common_all").to_lowercase()),
        picked: picked.is_empty(),
    };
    let options = values.into_iter().map(|value| SelectOption {
        value: value.to_string(),
        label: value.to_string(),
        picked: value == picked,
    });
    Select {
        name: column.key,
        options: std::iter::once(everything).chain(options).collect(),
        label,
    }
}

fn totals_of(entries: &[Entry]) -> Vec<Total> {
    let total = |label, value, note| Total {
        label: text(label),
        value: count(value),
        note: text(note),
    };
    vec![
        total("act_stat_actions", entries.len(), "act_stat_config"),
        total(
            "act_stat_modules",
            values_of(entries, |entry| &entry.module).len(),
            "act_stat_sources",
        ),
        total(
            "act_stat_users",
            values_of(entries, |entry| &entry.user).len(),
            "act_stat_unique",
        ),
    ]
}

impl Row {
    fn of(entry: &Entry, names: &Names, zone: &Tz) -> Self {
        let author = Author::of(&entry.user, &entry.details);
        let module = entry.module.trim().to_lowercase();
        let page = MODULE_PAGES.iter().find(|(name, _)| *name == module);
        let is_automatic = entry.event_type == AUTOMATIC;
        Self {
            time: entry
                .date_iso
                .with_timezone(zone)
                .format("%H:%M:%S")
                .to_string(),
            date: day(&entry.date_iso, zone),
            user: author.name,
            file: author
                .id
                .map(|id| svelte_page(&names.guild_id, &format!("/members/{id}"))),
            module: entry.module.clone(),
            module_page: page.map(|(_, page)| link_to(&names.guild_id, page)),
            action: entry.action.clone(),
            details: Details::of(&entry.details, names),
            kind: if is_automatic {
                text("lg_type_auto")
            } else {
                entry.event_type.clone()
            },
            is_automatic,
        }
    }
}
