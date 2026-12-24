//! Who has the most prestige points, here and across the servers, and the file
//! of a member: their points, how they moved, and the way to adjust them.
use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked,
    answer::{Overview, Streak, Tier},
    safe_color,
};
use crate::guild::access::Own;
use crate::guild::prestige::global_ranking;
use crate::guild::prestige::leaderboard;
use crate::guild::prestige::member_sheet;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::{
    formulaires::prestige::MemberPoints,
    pages::dashboard::shared::{
        member_visit::Visit,
        page_links::{link_to, query_of},
        translated_texts::{day, number, signed, text, text_with},
    },
    settings::SETTINGS,
};

const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";
const GLOBAL: &str = "global";
const MOST_GLOBAL: usize = 25;
/// The latest moves of points a file lists.
const MOVES_LISTED: usize = 8;
const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

/// `/ranked/leaderboard`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ranking {
    rows: Vec<Ranked>,
    total: i64,
    page: i64,
    page_count: i64,
    #[serde(default)]
    search_limited: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    rank: i64,
    user_id: String,
    rp: i64,
    tier: Tier,
    #[serde(default)]
    streak_days: i64,
    #[serde(default)]
    flames: usize,
    /// On how many servers, in the global ranking.
    #[serde(default)]
    guilds: i64,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

/// `/ranked/global`, as the bot answers it.
#[derive(Deserialize)]
struct Global {
    leaderboard: Vec<Ranked>,
}

/// `/ranked/members/{id}`, as the bot answers it.
#[derive(Deserialize)]
struct File {
    profile: Profile,
    #[serde(default)]
    history: Vec<Move>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    display_name: Option<String>,
    avatar_url: Option<String>,
    rank: i64,
    total_ranked: i64,
    rp: i64,
    peak_rp: i64,
    rp_remaining: i64,
    tier: Tier,
    next_tier: Option<Tier>,
    streak_days: i64,
    streak_alive: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Move {
    delta: i64,
    rp_after: i64,
    source: String,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Board {
    public_page: String,
    /// The ranking of the server, and the one across the servers.
    address: String,
    global_address: String,
    is_global: bool,
    search: String,
    /// `None` when the bot doesn't answer.
    found: Option<Found>,
    global: Option<Vec<Row>>,
    /// The server takes part in the global ranking; the tab that says so.
    is_in_global: bool,
    announcements: String,
    file: Option<MemberFile>,
    streaks: Vec<StreakRow>,
}

#[derive(Serialize)]
struct Found {
    /// The first three, on the first page of the whole ranking: the second,
    /// the first, the third.
    podium: Vec<Row>,
    rows: Vec<Row>,
    is_cut: bool,
    /// `None` for a single page.
    position: Option<String>,
    previous: Option<String>,
    next: Option<String>,
}

#[derive(Clone, Serialize)]
struct Row {
    rank: i64,
    medal: &'static str,
    name: String,
    avatar_url: Option<String>,
    flames: String,
    streak: String,
    tier: String,
    color: String,
    rp: String,
    servers: String,
    /// Their file, in the page.
    opens: String,
    is_open: bool,
}

#[derive(Serialize)]
struct StreakRow {
    rank: i64,
    name: String,
    avatar_url: Option<String>,
    flames: String,
    days: String,
    opens: String,
}

#[derive(Serialize)]
struct MemberFile {
    /// To the same page, where their points are given and taken.
    adjusts: String,
    form: MemberPoints,
    closes: String,
    /// `None` when the bot doesn't answer.
    shown: Option<ShownFile>,
}

#[derive(Serialize)]
struct ShownFile {
    name: String,
    avatar_url: Option<String>,
    rank: String,
    tier: String,
    color: String,
    tiles: Vec<(String, String, String)>,
    /// The path of the curve of their points, in a square of 100.
    curve: String,
    moves: Vec<ShownMove>,
}

#[derive(Serialize)]
struct ShownMove {
    delta: String,
    is_gain: bool,
    source: String,
    day: String,
    after: String,
}

/// Only Discord's images pass the page's policy.
fn avatar(url: Option<String>) -> Option<String> {
    url.filter(|url| url.starts_with(DISCORD_IMAGES))
}

fn named(name: Option<String>, id: &str) -> String {
    name.filter(|name| !name.is_empty())
        .unwrap_or_else(|| id.to_string())
}

fn days(count: i64) -> String {
    text_with("prg_streak_days", &[("days", &count.to_string())])
}

pub async fn load(
    visit: &Visit,
    overview: &Overview,
    asked: &Asked,
    zone: &Tz,
    request: &Page,
) -> Board {
    let id = visit.guild_id();
    let address = link_to(id, "/prestige/classement");
    let is_global = asked.vue.as_deref() == Some(GLOBAL);
    let search = asked.q.as_deref().unwrap_or_default().trim();
    let page = asked.page.unwrap_or(1).max(1).to_string();
    let opened = asked
        .membre
        .as_deref()
        .filter(|member| !member.is_empty() && member.bytes().all(|byte| byte.is_ascii_digit()));
    let view = if is_global { GLOBAL } else { "" };
    // The page as it is, with another member's file open, or none.
    let with = |member: &str| {
        format!(
            "{address}{}",
            query_of(&[
                ("vue", view),
                ("q", search),
                ("page", if page == "1" { "" } else { &page }),
                ("membre", member),
            ])
        )
    };

    let (found, global) = if is_global {
        let global = read_answer::<Global>(async {
            let path = format!("/ranked/global?limit={MOST_GLOBAL}");
            global_ranking::read(visit.engine(), Own(visit.member.clone()), query_in(&path)?).await
        })
        .await
        .map(|answer| {
            answer
                .leaderboard
                .into_iter()
                .map(|row| row.shown(String::new(), None))
                .collect::<Vec<Row>>()
        });
        (None, global)
    } else {
        let found = read_answer::<Ranking>(async {
            let path = format!(
                "/ranked/leaderboard?page={page}&search={}",
                urlencoding::encode(search)
            );
            leaderboard::read(visit.engine(), Own(visit.member.clone()), query_in(&path)?).await
        })
        .await
        .map(|answer| Found::of(answer, search, &address, opened, &with));
        (found, None)
    };
    // Empty again once the points are given.
    let mut points = request.form::<MemberPoints>(MemberPoints::NAME);
    points.forms_mut().clear_values();
    let file = match opened {
        Some(member) => Some(MemberFile {
            adjusts: with(member).replacen(&address, &format!("{address}/{member}/adjust"), 1),
            form: points,
            closes: with(""),
            shown: read_answer::<File>(async {
                member_sheet::read(
                    visit.engine(),
                    Own(visit.member.clone()),
                    path_with("user_id", member)?,
                )
                .await
            })
            .await
            .map(|file| ShownFile::of(file, member, zone)),
        }),
        None => None,
    };
    Board {
        public_page: format!("{}/{id}/prestige/classement", SETTINGS.dashboard_url),
        global_address: format!("{address}?vue={GLOBAL}"),
        is_global,
        search: search.to_string(),
        found,
        is_in_global: overview.config.global_leaderboard,
        global,
        announcements: link_to(id, "/prestige/annonces"),
        file,
        streaks: overview
            .streaks
            .iter()
            .map(|streak| StreakRow::of(streak, with(&streak.user_id)))
            .collect(),
        address,
    }
}

impl Found {
    fn of(
        page: Ranking,
        search: &str,
        address: &str,
        opened: Option<&str>,
        with: &impl Fn(&str) -> String,
    ) -> Self {
        let rows: Vec<Row> = page
            .rows
            .into_iter()
            .map(|row| {
                let opens = with(&row.user_id);
                row.shown(opens, opened)
            })
            .collect();
        let at = |number: i64| {
            let number = number.to_string();
            format!("{address}{}", query_of(&[("q", search), ("page", &number)]))
        };
        // Elsewhere the first three rows aren't the first three of the server.
        let podium = match rows.as_slice() {
            [first, second, third, ..] if search.is_empty() && page.page == 1 => {
                [(second, 1), (first, 0), (third, 2)]
                    .into_iter()
                    .map(|(row, place)| Row {
                        medal: MEDALS[place],
                        ..row.clone()
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        Self {
            podium,
            is_cut: page.search_limited,
            position: (page.page_count > 1).then(|| {
                text_with(
                    "prg_board_page",
                    &[
                        ("page", &page.page.to_string()),
                        ("pages", &page.page_count.to_string()),
                        ("total", &number(page.total)),
                    ],
                )
            }),
            previous: (page.page > 1).then(|| at(page.page - 1)),
            next: (page.page < page.page_count).then(|| at(page.page + 1)),
            rows,
        }
    }
}

impl Ranked {
    fn shown(self, opens: String, opened: Option<&str>) -> Row {
        Row {
            rank: self.rank,
            medal: "",
            is_open: opened == Some(self.user_id.as_str()),
            name: named(self.display_name, &self.user_id),
            avatar_url: avatar(self.avatar_url),
            flames: "🔥".repeat(self.flames),
            streak: days(self.streak_days),
            tier: self.tier.name,
            color: safe_color(&self.tier.color).to_string(),
            rp: number(self.rp),
            servers: text_with("prg_global_guilds", &[("count", &self.guilds.to_string())]),
            opens,
        }
    }
}

impl StreakRow {
    fn of(streak: &Streak, opens: String) -> Self {
        Self {
            rank: streak.rank,
            name: named(streak.display_name.clone(), &streak.user_id),
            avatar_url: avatar(streak.avatar_url.clone()),
            flames: "🔥".repeat(streak.flames.max(1)),
            days: days(streak.streak_days),
            opens,
        }
    }
}

impl ShownFile {
    fn of(file: File, id: &str, zone: &Tz) -> Self {
        let File { profile, history } = file;
        let streak = if profile.streak_alive {
            String::new()
        } else {
            text("prg_member_streak_broken")
        };
        let next = match &profile.next_tier {
            Some(tier) => text_with(
                "prg_member_next_value",
                &[("rp", &number(profile.rp_remaining)), ("tier", &tier.name)],
            ),
            None => text("prg_member_next_apex"),
        };
        Self {
            name: named(profile.display_name, id),
            avatar_url: avatar(profile.avatar_url),
            rank: text_with(
                "prg_member_rank",
                &[
                    ("rank", &profile.rank.to_string()),
                    ("total", &profile.total_ranked.to_string()),
                ],
            ),
            tier: profile.tier.name,
            color: safe_color(&profile.tier.color).to_string(),
            tiles: vec![
                ("RP".to_string(), number(profile.rp), String::new()),
                (
                    text("prg_member_peak"),
                    number(profile.peak_rp),
                    String::new(),
                ),
                (text("prg_member_streak"), days(profile.streak_days), streak),
                (text("prg_member_next"), next, String::new()),
            ],
            curve: curve_of(&history),
            moves: history
                .iter()
                .rev()
                .take(MOVES_LISTED)
                .map(|moved| ShownMove {
                    delta: signed(moved.delta),
                    is_gain: moved.delta >= 0,
                    source: source_of(&moved.source),
                    day: day(&moved.created_at, zone),
                    after: number(moved.rp_after),
                })
                .collect(),
        }
    }
}

/// Their points after each move, as a share of the most they had.
fn curve_of(history: &[Move]) -> String {
    if history.len() < 2 {
        return String::new();
    }
    let most = history
        .iter()
        .map(|moved| moved.rp_after)
        .max()
        .unwrap_or(1)
        .max(1) as f64;
    let last = (history.len() - 1) as f64;
    history
        .iter()
        .enumerate()
        .map(|(at, moved)| {
            let x = at as f64 / last * 100.0;
            let y = 100.0 - moved.rp_after as f64 / most * 100.0;
            format!("{}{x:.2},{y:.2}", if at == 0 { 'M' } else { 'L' })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn source_of(source: &str) -> String {
    let name = match source {
        "text" => "prg_source_text",
        "voice" => "prg_source_voice",
        "reaction" => "prg_source_reaction",
        "event" => "prg_source_event",
        "manual" => "prg_source_manual",
        "decay" => "prg_source_decay",
        "season" => "prg_source_season",
        other => return other.to_string(),
    };
    text(name)
}
