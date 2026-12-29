//! Who has the most prestige points, here and across the servers, and the file
//! of a member: their points, how they moved, and the way to adjust them.
mod bot_answers;
mod member_file;

use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use crate::{
    Asked,
    answer::{Overview, Streak},
};
use base_web::custom_domain::dashboard_url;
use bot_answers::{File, Global, Ranking};
use dashboard_frame::visit::member_visit::Visit;
use guild_core::access::Own;
use guild_prestige::{formulaires::MemberPoints, global_ranking, leaderboard, member_sheet};
use member_file::{MemberFile, ShownFile};
use tools::{
    answers::route_answers::{path_with, query_in, read_answer},
    page::page_links::{link_to, query_of},
    writing::translated_texts::{number, text_with},
};

const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

const GLOBAL: &str = "global";

const MOST_GLOBAL: usize = 25;

const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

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
                runique::urlencoding::encode(search)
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
        public_page: format!("{}/{id}/prestige/classement", dashboard_url()),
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
