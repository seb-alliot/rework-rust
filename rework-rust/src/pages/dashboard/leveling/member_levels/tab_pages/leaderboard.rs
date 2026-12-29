//! The members, the one with the most XP first.
use runique::prelude::*;

use crate::{Asked, answer::Stats, level_curve::LevelCurve};
use base_web::custom_domain::dashboard_url;
use dashboard_frame::visit::member_visit::Visit;
use guild_core::access::Own;
use guild_leveling::levels::leaderboard;
use guild_members::directory::identities;
use tools::{
    answers::route_answers::{query_in, read_answer},
    page::page_links::{link_to, server_sheet},
    people::boost_badges::BoostBadge,
    writing::translated_texts::{decimal, number, text, text_with},
};

const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// `/leveling/leaderboard`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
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
    user_id: String,
    xp: i64,
    level: i64,
    rank: i64,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

/// `/members/identities`, as the bot answers it.
#[derive(Deserialize)]
struct Identities {
    identities: HashMap<String, Option<Identity>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    server_tag: Option<ServerTag>,
    boosting_since: Option<DateTime<Utc>>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct ServerTag {
    #[serde(skip_serializing)]
    guild_id: String,
    tag: String,
    badge_url: Option<String>,
    /// The sheet of the server it comes from.
    #[serde(skip_deserializing)]
    sheet: Option<String>,
}

#[derive(Serialize)]
pub struct Leaderboard {
    public_page: String,
    address: String,
    title: String,
    /// Empty for a server nobody has earned XP on.
    figures: Vec<(String, String)>,
    search: String,
    /// `None` when the bot doesn't answer.
    found: Option<Found>,
}

#[derive(Serialize)]
struct Found {
    /// The first three, on the first page of the whole ranking.
    podium: Vec<Row>,
    rows: Vec<Row>,
    is_cut: bool,
    /// What to say when there is no one.
    none: String,
    /// `None` for a single page.
    position: Option<String>,
    previous: Option<String>,
    next: Option<String>,
}

#[derive(Clone, Serialize)]
struct Row {
    rank: i64,
    name: String,
    /// Their account's name, when it isn't the one above.
    account: Option<String>,
    avatar_url: Option<String>,
    /// Their file, for who may see the members.
    file: Option<String>,
    level: String,
    short_level: String,
    xp: String,
    /// Within their level.
    percent: f64,
    progress: String,
    tag: Option<ServerTag>,
    boost: Option<BoostBadge>,
}

pub async fn load(
    visit: &Visit,
    stats: &Stats,
    curve: LevelCurve,
    asked: &Asked,
    shows_files: bool,
) -> Leaderboard {
    let id = visit.guild_id();
    let search = asked.q.as_deref().unwrap_or_default().trim();
    let page = asked.page.unwrap_or(1).max(1);
    let address = link_to(id, "/leveling/leaderboard");
    let found = read_answer::<Page>(async {
        let path = format!(
            "/leveling/leaderboard?page={page}&search={}",
            runique::urlencoding::encode(search)
        );
        leaderboard::read(visit.engine(), Own(visit.member.clone()), query_in(&path)?).await
    })
    .await;
    let found = match found {
        Some(page) => {
            let who = identities(visit, &page.rows).await;
            Some(Found::of(id, page, &who, curve, search, &address, |user| {
                shows_files.then(|| link_to(id, &format!("/members/{user}")))
            }))
        }
        None => None,
    };
    Leaderboard {
        public_page: format!("{}/{id}/leveling/classement", dashboard_url()),
        title: text_with(
            "lv_leaderboard_title",
            &[("count", &stats.member_count.to_string())],
        ),
        figures: figures(stats),
        search: search.to_string(),
        address,
        found,
    }
}

fn figures(stats: &Stats) -> Vec<(String, String)> {
    if stats.member_count == 0 {
        return Vec::new();
    }
    [
        ("lv_stat_members", number(stats.member_count)),
        ("lv_stat_maxlevel", number(stats.max_level)),
        ("lv_stat_avglevel", number(stats.avg_level)),
        (
            "lv_stat_totalxp",
            format!("{}k", decimal(stats.total_xp as f64 / 1000.0, 1)),
        ),
    ]
    .into_iter()
    .map(|(label, value)| (text(label), value))
    .collect()
}

/// The tags and the badges of these members; none when the bot doesn't answer.
async fn identities(visit: &Visit, rows: &[Ranked]) -> HashMap<String, Option<Identity>> {
    if rows.is_empty() {
        return HashMap::new();
    }
    let ids: Vec<&str> = rows.iter().map(|row| row.user_id.as_str()).collect();
    read_answer::<Identities>(async {
        let path = format!("/members/identities?ids={}", ids.join(","));
        identities::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
    })
    .await
    .map_or_else(HashMap::new, |answer| answer.identities)
}

impl Found {
    fn of(
        guild_id: &str,
        page: Page,
        who: &HashMap<String, Option<Identity>>,
        curve: LevelCurve,
        search: &str,
        address: &str,
        file_of: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let rows: Vec<Row> = page
            .rows
            .into_iter()
            .map(|row| {
                let identity = who.get(&row.user_id).and_then(Option::as_ref);
                Row {
                    file: file_of(&row.user_id),
                    ..row.shown(guild_id, curve, identity)
                }
            })
            .collect();
        let at = |number: i64| {
            if search.is_empty() {
                format!("{address}?page={number}")
            } else {
                format!(
                    "{address}?q={}&page={number}",
                    runique::urlencoding::encode(search)
                )
            }
        };
        Self {
            podium: if search.is_empty() && page.page == 1 {
                rows.iter().take(3).cloned().collect()
            } else {
                Vec::new()
            },
            is_cut: page.search_limited,
            none: if search.is_empty() {
                text("lv_leaderboard_empty")
            } else {
                text_with("lv_no_member_found", &[("query", search)])
            },
            position: (page.page_count > 1).then(|| {
                text_with(
                    "lv_page_position",
                    &[
                        ("page", &page.page.to_string()),
                        ("pageCount", &page.page_count.to_string()),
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
    /// Its file is left out.
    fn shown(self, guild_id: &str, curve: LevelCurve, identity: Option<&Identity>) -> Row {
        let start = curve.xp_for(self.level - 1);
        let needed = (curve.xp_for(self.level) - start).max(1);
        let earned = (self.xp - start).clamp(0, needed);
        let named = |name: Option<String>| name.filter(|name| !name.is_empty());
        let (shown, account) = (named(self.display_name), named(self.username));
        Row {
            rank: self.rank,
            account: account
                .as_ref()
                .filter(|account| shown.as_ref().is_some_and(|name| name != *account))
                .map(|account| format!("@{account}")),
            name: shown
                .or(account)
                .unwrap_or_else(|| text("lv_unknown_member")),
            // Anything but Discord's images is refused by the page's policy.
            avatar_url: self
                .avatar_url
                .filter(|url| url.starts_with(DISCORD_IMAGES)),
            file: None,
            level: text_with("lv_level_n", &[("level", &self.level.to_string())]),
            short_level: format!("Lvl {}", self.level),
            xp: format!("{} XP", number(self.xp)),
            percent: (earned as f64 / needed as f64 * 1000.0).round() / 10.0,
            progress: format!("{} / {} XP", number(earned), number(needed)),
            tag: identity
                .and_then(|identity| identity.server_tag.clone())
                .map(|tag| ServerTag {
                    sheet: server_sheet(guild_id, &tag.guild_id),
                    badge_url: tag.badge_url.filter(|url| url.starts_with(DISCORD_IMAGES)),
                    ..tag
                }),
            boost: identity
                .and_then(|identity| identity.boosting_since)
                .map(BoostBadge::since),
        }
    }
}
