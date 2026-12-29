//! The rankings other bots show, as each of them answers.
//!
//! When one gives a level, the level is kept with how far the member is in it, not
//! the experience: the curves differ, and the level is what members know and what
//! the roles follow.
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t};

use base_writing::{format::is_discord_id, sent_values::number_in};

/// Beyond, a level is a mistake.
const HIGHEST_LEVEL: f64 = 10_000.0;
/// What MEE6 gives on a page that isn't its last.
const MEE6_PAGE: usize = 1000;

#[derive(Clone, Copy, PartialEq)]
pub enum Source {
    Mee6,
    Draftbot,
    Lurkr,
    /// Read with a key of the server, and gives a score without a level.
    Tatsu,
}

/// What a source says of a member.
pub enum Standing {
    Level {
        level: f64,
        /// From 0 to 1.
        progress: f64,
    },
    Xp(f64),
}

pub struct ExternalMember {
    pub user_id: String,
    pub standing: Standing,
}

/// Why a ranking can't be read. Said in the language of who asks, later than it
/// happens.
#[derive(Clone, Copy)]
pub enum Unreadable {
    NoAnswer,
    Refused(u16),
    Private,
    NoRanking,
    /// Not even JSON.
    NotJson,
    /// JSON, but not that of a ranking: these pages may change without a word.
    Changed,
    TooManyRequests,
    KeyNeeded,
}

impl Unreadable {
    pub fn said(&self, source: Source) -> String {
        let key = match self {
            Self::NoAnswer => "no_answer".to_string(),
            Self::Refused(_) => "read_refused".to_string(),
            Self::Private => format!("private_{}", source.name()),
            Self::NoRanking => "no_board".to_string(),
            Self::NotJson => "unreadable".to_string(),
            Self::Changed => format!("{}_format", source.name()),
            Self::TooManyRequests => "rate_limited".to_string(),
            Self::KeyNeeded => "need_key".to_string(),
        };
        let said = t(&format!("bot.x9_lvlimport_{key}")).replace("{source}", source.label());
        match self {
            Self::Refused(code) => said.replace("{code}", &code.to_string()),
            _ => said,
        }
    }
}

/// A page of a ranking, and whether another one follows.
pub struct SourcePage {
    pub members: Vec<ExternalMember>,
    pub is_last: bool,
    /// How many pages there are, for a source that says it.
    pub count: Option<f64>,
    /// How many lines it holds, those left out too.
    pub lines: usize,
}

impl Source {
    pub fn named(name: &str) -> Option<Self> {
        [Self::Mee6, Self::Draftbot, Self::Lurkr, Self::Tatsu]
            .into_iter()
            .find(|source| source.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Mee6 => "mee6",
            Self::Draftbot => "draftbot",
            Self::Lurkr => "lurkr",
            Self::Tatsu => "tatsu",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Mee6 => "MEE6",
            Self::Draftbot => "DraftBot",
            Self::Lurkr => "Lurkr",
            Self::Tatsu => "Tatsu",
        }
    }

    /// The address of a page, counted from 0; `lines`: how many were read before it.
    pub fn address(self, guild_id: &str, page: usize, lines: usize) -> String {
        match self {
            Self::Mee6 => format!(
                "https://mee6.xyz/api/plugins/levels/leaderboard/{guild_id}?limit={MEE6_PAGE}&page={page}"
            ),
            Self::Draftbot => {
                format!("https://api.draftbot.fr/activities/levels/{guild_id}?page={page}")
            }
            // Counted from 1 there.
            Self::Lurkr => format!(
                "https://api.lurkr.gg/v2/levels/{guild_id}?page={}",
                page + 1
            ),
            Self::Tatsu => {
                format!("https://api.tatsu.gg/v1/guilds/{guild_id}/rankings/all?offset={lines}")
            }
        }
    }

    pub fn page_in(self, answer: &Value) -> Result<SourcePage, Unreadable> {
        let list = match self {
            Self::Mee6 => "players",
            Self::Draftbot => "users",
            Self::Lurkr => "levels",
            Self::Tatsu => "rankings",
        };
        let lines = answer[list].as_array().ok_or(Unreadable::Changed)?;
        let members: Vec<ExternalMember> = lines
            .iter()
            .filter_map(|line| self.member_in(line))
            .collect();
        let count = match self {
            Self::Draftbot => number_of(&answer["total"]),
            _ => None,
        };
        let is_last = match self {
            Self::Mee6 => members.len() < MEE6_PAGE,
            // Its pages aren't full, those who left are missing: only an empty one is
            // the last when their number isn't said.
            Self::Draftbot => members.is_empty() && count.is_none(),
            Self::Lurkr => members.is_empty(),
            Self::Tatsu => lines.is_empty(),
        };
        Ok(SourcePage {
            members,
            is_last,
            count,
            lines: lines.len(),
        })
    }

    /// `None` for a line that makes no sense: it comes from outside. Lurkr hides who
    /// asked for it behind `anonymous:N`.
    fn member_in(self, line: &Value) -> Option<ExternalMember> {
        let id = match self {
            Self::Mee6 | Self::Draftbot => "id",
            Self::Lurkr => "userId",
            Self::Tatsu => "user_id",
        };
        let user_id = line[id].as_str().filter(|id| is_discord_id(id))?;
        let standing = if self == Self::Tatsu {
            let score = number_of(&line["score"]).filter(|score| *score >= 0.0)?;
            Standing::Xp(score.floor())
        } else {
            let is_level =
                |level: &f64| level.fract() == 0.0 && (0.0..=HIGHEST_LEVEL).contains(level);
            let level = number_of(&line["level"]).filter(is_level)?;
            let progress = match self {
                // The XP in the level, that of the level, then the whole of it.
                Self::Mee6 => ratio(
                    number_of(&line["detailed_xp"][0]),
                    number_of(&line["detailed_xp"][1]),
                ),
                Self::Draftbot => ratio(
                    number_of(&line["currentLevelXp"]),
                    number_of(&line["levelXp"]),
                ),
                _ => ratio(number_of(&line["progress"]), Some(100.0)),
            };
            Standing::Level { level, progress }
        };
        Some(ExternalMember {
            user_id: user_id.to_string(),
            standing,
        })
    }
}

/// A number, sent as such or as text.
fn number_of(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| number_in(value.as_str()?))
}

fn ratio(held: Option<f64>, needed: Option<f64>) -> f64 {
    match (held, needed) {
        (Some(held), Some(needed)) if needed > 0.0 => (held / needed).clamp(0.0, 1.0),
        _ => 0.0,
    }
}
