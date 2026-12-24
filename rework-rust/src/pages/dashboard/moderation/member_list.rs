//! `/dashboard/{guild_id}/members`: the server's members, searched and sorted by
//! the bot. Each opens their sheet, `member_sheet/`.
use chrono_tz::Tz;
use runique::prelude::serde_json;
use runique::{http::request::Request as Page, prelude::*};

use crate::common::response::Failure;
use crate::guild::members::{progression_export, search};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        csv_file::CsvFile,
        form_choices::{Select, SelectOption},
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::{query_in, read_answer},
        translated_texts::{Texts, ago, day, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/member_list.html";
const PART: &str = "pages/dashboard/moderation/_member_list_content.html";
const PATH: &str = "/members";
const PAGE_SIZES: [u32; 3] = [12, 24, 48];
const PAGE_SIZE: u32 = 24;
/// Older than that, a date says more than "45 days ago".
const RECENT_DAYS: i64 = 30;

const TEXTS: &[&str] = &[
    "home_no_data",
    "mb_col_activity",
    "mb_col_messages",
    "mb_error_load",
    "mb_no_result",
    "mb_no_result_desc",
    "mb_page_desc",
    "mb_page_title",
    "mb_reset_filters",
    "mb_search_placeholder",
];

/// The columns of the exported file: their text and where the bot puts them.
const EXPORTED: [(&str, &str); 10] = [
    ("mcm_discord_id", "userId"),
    ("home_member", "username"),
    ("lv_level", "level"),
    ("", "xp"),
    ("export_col_currency", "coins"),
    ("export_col_rpg_level", "rpgLevel"),
    ("export_col_rpg_xp", "rpgXp"),
    ("export_col_daily_streak", "dailyStreak"),
    ("export_col_quests", "questsCompleted"),
    ("export_col_rpg_quests", "rpgQuestsCompleted"),
];

/// The search, as the page's address writes it. A filter is one of its known
/// values: the first when it isn't.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    q: String,
    sort: String,
    order: String,
    kind: String,
    presence: String,
    size: Option<u32>,
    page: Option<u32>,
}

/// A filter: its name in the address, its text, and its values with theirs. The
/// first value is the one of a page without filter.
struct Filter {
    name: &'static str,
    label: &'static str,
    values: &'static [(&'static str, &'static str)],
}

const SORT: Filter = Filter {
    name: "sort",
    label: "mb_sort_label",
    values: &[
        ("lastSeenAt", "mb_sort_last_activity"),
        ("messageCount", "mb_sort_messages"),
        ("guildJoinedAt", "mb_sort_joined"),
    ],
};
const ORDER: Filter = Filter {
    name: "order",
    label: "mb_sort_label",
    values: &[("desc", "mb_sort_desc"), ("asc", "mb_sort_asc")],
};
const KIND: Filter = Filter {
    name: "kind",
    label: "mb_filter_type_label",
    values: &[
        ("human", "mb_filter_humans"),
        ("bot", "mb_filter_bots"),
        ("all", "common_all"),
    ],
};
const PRESENCE: Filter = Filter {
    name: "presence",
    label: "mb_filter_presence_label",
    values: &[
        ("on_server", "mb_status_present"),
        ("left", "mb_status_left"),
        ("all", "common_all"),
    ],
};

/// The search once checked.
struct Search {
    text: String,
    sort: &'static str,
    order: &'static str,
    kind: &'static str,
    presence: &'static str,
    size: u32,
    page: u32,
}

/// `/members/search`, as `guild::members::search` answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    members: Vec<Member>,
    total_found: i64,
    total_pages: u32,
    on_server_count: i64,
    left_count: i64,
    bot_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    is_bot: bool,
    last_seen_at: Option<DateTime<Utc>>,
    message_count: i64,
    is_on_server: bool,
    presence_status: Option<String>,
}

/// What `pages/dashboard/moderation/member_list.html` shows.
#[derive(Serialize)]
struct MembersPage {
    query: String,
    selects: Vec<Select>,
    /// The page without any filter.
    address: String,
    is_filtered: bool,
    /// `None` when nothing answers.
    found: Option<Found>,
    export: Export,
    text: Texts,
}

#[derive(Serialize)]
struct Found {
    summary: String,
    members: Vec<Card>,
    count: String,
    /// `2 / 7`; `None` for a single page.
    position: Option<String>,
    previous: Option<String>,
    next: Option<String>,
}

#[derive(Serialize)]
struct Card {
    name: String,
    username: String,
    avatar_url: Option<String>,
    is_bot: bool,
    has_left: bool,
    status: &'static str,
    last_seen: String,
    messages: String,
    href: String,
}

#[derive(Serialize)]
struct Export {
    label: String,
    items: Vec<ExportItem>,
}

#[derive(Serialize)]
struct ExportItem {
    label: &'static str,
    href: String,
    icon: &'static str,
}

pub async fn members(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let search = Search::checked(request.query().unwrap_or_default());
    let path = search.route();
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(async {
            search::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
        }),
        visit.timezone(&engine),
    );
    let (Some((shell, _)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = MembersPage {
        selects: search.selects(),
        address: link_to(id, PATH),
        is_filtered: !search.is_plain(),
        found: answer.map(|answer| Found::of(answer, &search, id, &zone)),
        export: Export {
            label: text("an_export_button"),
            items: vec![
                ExportItem {
                    label: "CSV",
                    href: link_to(id, PATH) + "/progression.csv",
                    icon: "download",
                },
                ExportItem {
                    label: "JSON",
                    href: format!("/api/dashboard/guilds/{id}/exports/progression"),
                    icon: "download",
                },
            ],
        },
        query: search.text,
        text: texts(TEXTS),
    };
    let template = if is_from_htmx(&request.headers) {
        PART
    } else {
        TEMPLATE
    };
    Ok(render_page(
        request,
        template,
        Some(&shell),
        "members",
        &page,
    ))
}

/// `/members/progression.csv`: the level, coins and quests of every member.
pub async fn export_progression(visit: Visit) -> Result<Response, Failure> {
    #[derive(Deserialize)]
    struct Progression {
        members: Vec<serde_json::Map<String, serde_json::Value>>,
    }
    let read = progression_export::read(visit.engine(), visit.member.clone());
    let Some(progression) = read_answer::<Progression>(read).await else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let titles = EXPORTED.map(|(name, _)| match name {
        "" => "XP".to_string(),
        name => text(name),
    });
    let mut file = CsvFile::with_titles(titles.iter().map(String::as_str));
    for member in &progression.members {
        let cells = EXPORTED.map(|(_, key)| match member.get(key) {
            Some(serde_json::Value::String(text)) => text.clone(),
            Some(serde_json::Value::Null) | None => String::new(),
            Some(value) => value.to_string(),
        });
        file.add(cells.iter().map(String::as_str));
    }
    Ok(file.download("kotbo_progression_membres.csv"))
}

impl Filter {
    fn checked(&self, asked: &str) -> &'static str {
        self.values
            .iter()
            .find(|(value, _)| *value == asked)
            .unwrap_or(&self.values[0])
            .0
    }

    fn select(&self, picked: &str) -> Select {
        Select {
            name: self.name,
            label: text(self.label),
            options: self
                .values
                .iter()
                .map(|(value, label)| SelectOption {
                    value: (*value).to_string(),
                    label: text(label),
                    picked: *value == picked,
                })
                .collect(),
        }
    }
}

impl Search {
    fn checked(asked: Asked) -> Self {
        Self {
            text: asked.q.trim().to_string(),
            sort: SORT.checked(&asked.sort),
            order: ORDER.checked(&asked.order),
            kind: KIND.checked(&asked.kind),
            presence: PRESENCE.checked(&asked.presence),
            size: asked
                .size
                .filter(|size| PAGE_SIZES.contains(size))
                .unwrap_or(PAGE_SIZE),
            page: asked.page.unwrap_or(1).max(1),
        }
    }

    fn is_plain(&self) -> bool {
        self.text.is_empty()
            && self.size == PAGE_SIZE
            && [
                (&SORT, self.sort),
                (&ORDER, self.order),
                (&KIND, self.kind),
                (&PRESENCE, self.presence),
            ]
            .iter()
            .all(|(filter, picked)| filter.values[0].0 == *picked)
    }

    /// Where our own route looks for them.
    fn route(&self) -> String {
        format!(
            "/members/search?q={}&limit={}&page={}&sortBy={}&sortOrder={}&botFilter={}&serverStatus={}",
            urlencoding::encode(&self.text),
            self.size,
            self.page,
            self.sort,
            self.order,
            self.kind,
            self.presence,
        )
    }

    /// The address of another page of the same search.
    fn page_address(&self, guild_id: &str, page: u32) -> String {
        format!(
            "{}?q={}&sort={}&order={}&kind={}&presence={}&size={}&page={page}",
            link_to(guild_id, PATH),
            urlencoding::encode(&self.text),
            self.sort,
            self.order,
            self.kind,
            self.presence,
            self.size,
        )
    }

    fn selects(&self) -> Vec<Select> {
        let sizes = Select {
            name: "size",
            label: text("mb_per_page"),
            options: PAGE_SIZES
                .iter()
                .map(|size| SelectOption {
                    value: size.to_string(),
                    label: format!("{} : {size}", text("mb_per_page")),
                    picked: *size == self.size,
                })
                .collect(),
        };
        vec![
            SORT.select(self.sort),
            ORDER.select(self.order),
            KIND.select(self.kind),
            PRESENCE.select(self.presence),
            sizes,
        ]
    }
}

impl Found {
    fn of(answer: Answer, search: &Search, guild_id: &str, zone: &Tz) -> Self {
        let pages = answer.total_pages.max(1);
        let page = search.page.min(pages);
        let summary = [
            text_with(
                "mb_stat_online",
                &[("count", &number(answer.on_server_count))],
            ),
            text_with("mb_stat_left", &[("count", &number(answer.left_count))]),
            match answer.bot_count {
                1 => text("mb_stat_bots_one"),
                count => text_with("mb_stat_bots", &[("count", &number(count))]),
            },
        ]
        .join(" · ");
        Self {
            summary,
            count: text_with(
                "mb_pagination_count",
                &[
                    ("shown", &answer.members.len().to_string()),
                    ("total", &number(answer.total_found)),
                ],
            ),
            position: (pages > 1).then(|| format!("{page} / {pages}")),
            previous: (page > 1).then(|| search.page_address(guild_id, page - 1)),
            next: (page < pages).then(|| search.page_address(guild_id, page + 1)),
            members: answer
                .members
                .into_iter()
                .map(|member| Card::of(member, guild_id, zone))
                .collect(),
        }
    }
}

impl Card {
    fn of(member: Member, guild_id: &str, zone: &Tz) -> Self {
        let last_seen = match &member.last_seen_at {
            None => text("mb_unknown"),
            Some(at) if (Utc::now() - at).num_days() < RECENT_DAYS => ago(at),
            Some(at) => day(at, zone),
        };
        Self {
            name: member
                .display_name
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| text("mb_no_name")),
            username: member.username.unwrap_or_else(|| member.id.clone()),
            // Anything but Discord's images is refused by the page's policy.
            avatar_url: member
                .avatar_url
                .filter(|url| url.starts_with("https://cdn.discordapp.com/")),
            is_bot: member.is_bot,
            has_left: !member.is_on_server,
            status: match member.presence_status.as_deref() {
                Some("online") => "online",
                Some("idle") => "idle",
                Some("dnd") => "dnd",
                _ => "offline",
            },
            last_seen,
            messages: number(member.message_count),
            href: link_to(guild_id, &format!("{PATH}/{}", member.id)),
        }
    }
}
