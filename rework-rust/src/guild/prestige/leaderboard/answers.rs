//! What the leaderboard answers: its lines, with who they are about.
use runique::prelude::{serde_json::Value, *};

use super::{Member, flames};
use crate::ladder::{self, Tier};
use base_discord_people::identities::Identity;

/// `line` with who it is about: `null` for someone nobody knows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named<'a, T> {
    #[serde(flatten)]
    pub line: T,
    pub display_name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
}

/// `line`, about `user_id`, with their name and their picture.
pub fn named<'a, T>(line: T, user_id: &str, known: &'a HashMap<String, Identity>) -> Named<'a, T> {
    let who = known.get(user_id);
    let picture = who.and_then(|who| who.avatar_url.as_deref());
    Named {
        line,
        display_name: who.map(|who| who.name.as_str()),
        avatar_url: picture.filter(|url| !url.is_empty()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedLine<'a> {
    pub rank: i64,
    pub user_id: &'a str,
    pub rp: i32,
    pub tier: &'a Tier,
    pub streak_days: i32,
    pub flames: u8,
    pub percent: i64,
}

pub(super) fn line<'a>(
    (user_id, points, streak_days): &'a Member,
    rank: i64,
    tiers: &'a [Tier],
    known: &'a HashMap<String, Identity>,
) -> Named<'a, RankedLine<'a>> {
    let climb = ladder::place_on_ladder(i64::from(*points), tiers);
    let line = RankedLine {
        rank,
        user_id,
        rp: *points,
        tier: climb.tier,
        streak_days: *streak_days,
        flames: flames(*streak_days),
        percent: climb.percent,
    };
    named(line, user_id, known)
}

/// A line written down at the end, with the tier it names; `null` for a tier the
/// ladder no longer has.
#[derive(Serialize)]
pub struct ClosedLine<'a> {
    #[serde(flatten)]
    pub entry: Value,
    pub tier: Option<&'a Tier>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardReadAnswer<'a> {
    pub rows: Vec<Named<'a, RankedLine<'a>>>,
    pub total: u64,
    pub page: u64,
    pub page_count: u64,
    pub search_limited: bool,
}

#[derive(Serialize)]
pub struct ServerLeaderboardAnswer<'a> {
    pub leaderboard: Vec<Named<'a, RankedLine<'a>>>,
}
