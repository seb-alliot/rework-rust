//! The rankings of a season: the XP earned during it, and the points of the
//! ranked mode.
use runique::prelude::*;

use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::translated_texts::{number, text_with},
};

const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// `/seasons/{id}/leaderboard`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaderboards {
    #[serde(default)]
    pub leaderboard: Vec<XpStanding>,
    #[serde(default)]
    pub ranked_standings: Vec<RankedStanding>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    user_id: String,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XpStanding {
    #[serde(flatten)]
    person: Person,
    rank: i64,
    xp: i64,
    level: i64,
    messages_count: i64,
    voice_minutes: i64,
}

#[derive(Deserialize)]
pub struct RankedStanding {
    #[serde(flatten)]
    person: Person,
    rank: i64,
    rp: i64,
    tier: Option<Division>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Division {
    name: String,
    color: String,
}

/// As `components/seasons/standings.html` takes it.
#[derive(Serialize)]
pub struct Standing {
    rank: i64,
    name: String,
    avatar_url: Option<String>,
    /// The member's file.
    href: String,
    title: String,
    score: String,
    /// Their XP, in percent of the first one's.
    share: Option<i64>,
    detail: String,
    division: Option<Division>,
}

pub fn by_xp<'a>(entries: impl Iterator<Item = &'a XpStanding>, guild_id: &str) -> Vec<Standing> {
    let mut highest = 0;
    entries
        .map(|entry| {
            highest = highest.max(entry.xp).max(1);
            Standing {
                share: Some(entry.xp * 100 / highest),
                detail: text_with(
                    "sea_row_activity",
                    &[
                        ("level", &entry.level.to_string()),
                        ("messages", &number(entry.messages_count)),
                        ("voice", &number(entry.voice_minutes)),
                    ],
                ),
                ..entry
                    .person
                    .at(entry.rank, format!("+{} XP", number(entry.xp)), guild_id)
            }
        })
        .collect()
}

pub fn by_points(entries: &[RankedStanding], guild_id: &str) -> Vec<Standing> {
    entries
        .iter()
        .map(|entry| Standing {
            division: entry.tier.clone(),
            ..entry
                .person
                .at(entry.rank, format!("{} RP", number(entry.rp)), guild_id)
        })
        .collect()
}

impl Person {
    fn at(&self, rank: i64, score: String, guild_id: &str) -> Standing {
        let name = self.display_name.as_ref().unwrap_or(&self.user_id);
        Standing {
            rank,
            name: name.clone(),
            // Anything but Discord's images is refused by the page's policy.
            avatar_url: self
                .avatar_url
                .clone()
                .filter(|url| url.starts_with(DISCORD_IMAGES)),
            href: link_to(guild_id, &format!("/members/{}", self.user_id)),
            title: text_with("sx_open_member", &[("name", name)]),
            score,
            share: None,
            detail: String::new(),
            division: None,
        }
    }
}
