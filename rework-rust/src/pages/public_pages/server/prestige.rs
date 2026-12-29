//! `/{guild_id}/prestige/classement`: the members by ranked points, their tier
//! and their streak. The script filters the rows by what is searched.
use runique::{axum::extract::Request, prelude::*};

use super::{
    FRAME_TEXTS, Face, GuildInPath, Notice, Server, open_public_page, rendered, safe_color,
    short_number,
};
use base_bot::relay::Refusal;
use guild_prestige::public_ranking;
use tools::{
    answers::{
        refusal_texts,
        route_answers::{path_with, read_answer_or_why},
    },
    writing::{
        kept_texts::kept_lists,
        translated_texts::{Texts, number, text, text_with},
    },
};

const TEMPLATE: &str = "pages/public_server/prestige.html";
const OLD_AS: &str = "leaderboard-prestige";
const USUAL_COLOR: &str = "#94a3b8";
/// In the order they stand, the first in the middle.
const PODIUM: [(usize, &str); 3] = [(1, "🥈"), (0, "🥇"), (2, "🥉")];

const TEXTS: &[&str] = &[
    "prestige_public_clear_search",
    "prestige_public_header_subtitle",
    "prestige_public_no_result",
    "prestige_public_search_placeholder",
    "prestige_public_stat_members",
    "prestige_public_stat_streak",
    "prestige_public_stat_top_tier",
    "prestige_public_stat_total_rp",
];

/// `/api/public/guilds/{guild_id}/ranked`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    enabled: bool,
    guild_name: Option<String>,
    guild_icon: Option<String>,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    rank: i64,
    user_id: String,
    rp: i64,
    streak_days: i64,
    flames: usize,
    /// How far it is in its tier.
    percent: f64,
    tier: Tier,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct Tier {
    name: String,
    color: String,
}

/// What `pages/public_server/prestige.html` shows.
#[derive(Serialize)]
struct PrestigePage {
    server: Server,
    title: String,
    description: String,
    notice: Option<Notice>,
    figures: Option<Figures>,
    podium: Vec<Place>,
    rows: Vec<Row>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Figures {
    members: usize,
    top_tier: String,
    best_streak: i64,
    points: String,
}

#[derive(Serialize)]
struct Place {
    medal: &'static str,
    row: Row,
}

#[derive(Serialize)]
struct Row {
    rank: i64,
    face: Face,
    points: String,
    flames: String,
    streak: String,
    percent: f64,
    tier: String,
    color: String,
    /// What the search reads.
    words: String,
}

impl Row {
    fn of(entry: &Entry) -> Self {
        let name = entry.display_name.as_deref().unwrap_or(&entry.user_id);
        let days = entry.streak_days.to_string();
        Self {
            rank: entry.rank,
            face: Face::of(&entry.user_id, name, entry.avatar_url.as_deref()),
            points: number(entry.rp),
            flames: "🔥".repeat(entry.flames),
            streak: text_with("prestige_public_streak", &[("days", &days)]),
            percent: entry.percent,
            tier: entry.tier.name.clone(),
            color: safe_color(&entry.tier.color)
                .unwrap_or(USUAL_COLOR)
                .to_string(),
            words: format!("{name} {}", entry.user_id),
        }
    }
}

pub async fn prestige(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    let request = match open_public_page(&engine, &guild_id, Some(OLD_AS), request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let server = guild_id.clone();
    let answer = read_answer_or_why::<Answer>(async move {
        let path = path_with("guild_id", &server)?;
        public_ranking::read(Extension(engine), path).await
    })
    .await;
    let page = PrestigePage::of(guild_id, answer);
    rendered(request, TEMPLATE, "prestige", &page).await
}

impl PrestigePage {
    fn of(guild_id: String, answer: Result<Answer, Refusal>) -> Self {
        let (answer, notice) = match answer {
            Ok(answer) if answer.enabled => (answer, None),
            Ok(answer) => {
                let closed = Notice::new(
                    "lock",
                    text("prestige_public_disabled_title"),
                    text("prestige_public_disabled_desc"),
                );
                (answer, Some(closed))
            }
            Err(refusal) => {
                let why = refusal_texts::refusal_text(refusal);
                let failed = Notice::failure(text("prestige_public_error_title"), why);
                (Answer::default(), Some(failed))
            }
        };
        let entries = &answer.entries;
        let points = entries.iter().map(|entry| entry.rp).sum();
        let figures = entries.first().map(|first| Figures {
            members: entries.len(),
            top_tier: first.tier.name.clone(),
            best_streak: entries
                .iter()
                .map(|entry| entry.streak_days)
                .max()
                .unwrap_or_default(),
            points: short_number(points, number),
        });
        let podium = if entries.len() < PODIUM.len() {
            Vec::new()
        } else {
            PODIUM
                .iter()
                .map(|(at, medal)| Place {
                    medal,
                    row: Row::of(&entries[*at]),
                })
                .collect()
        };
        let rows = entries.iter().map(Row::of).collect();
        let server = Server::of(guild_id, answer.guild_name, answer.guild_icon);
        let named = [("guildName", server.said())];
        Self {
            title: text_with("prestige_public_page_title", &named),
            description: text_with("prestige_public_meta_desc", &named),
            server,
            notice,
            figures,
            podium,
            rows,
            text: kept_lists(&[TEXTS, FRAME_TEXTS]),
        }
    }
}
