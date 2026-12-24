//! The clans by their points of the season, their members, and the latest points
//! won, as `components/public_server/clans.html` shows them.
use runique::prelude::*;

use super::{
    Asked, ago, amount,
    answer::{Clan, Clans, Found, Participant, Score},
    color_or_usual, matches, signed,
};
use crate::server::Face;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

const MEMBERS_SHOWN: usize = 10;

#[derive(Serialize)]
pub struct ClanCard {
    pub id: String,
    pub name: String,
    pub color: String,
    pub members: String,
    pub member_count: i64,
    pub points: String,
    /// What its members still owe, whatever happens to their bets.
    pub owed: Option<String>,
    pub owed_badge: Option<String>,
    pub people: Vec<Member>,
    /// How many more the search found.
    pub more: Option<String>,
}

#[derive(Serialize)]
pub struct Member {
    rank: String,
    /// `1`, `2` or `3` for the first ones.
    podium: Option<i64>,
    face: Face,
    points: Option<String>,
}

#[derive(Serialize)]
pub struct ScoreRow {
    when: String,
    is_clan: bool,
    color: String,
    face: Face,
    clan: Option<String>,
    source: String,
    /// As a `pub-pill`.
    tone: &'static str,
    icon: Option<&'static str>,
    amount: String,
    is_loss: bool,
    credit: Option<String>,
}

/// What a point was won with: its text, its tone and its icon.
fn source_of(source: &str) -> (&'static str, &'static str, Option<&'static str>) {
    match source {
        "ADMIN" => ("clan_public_admin_badge", "violet", None),
        "BOOST" => ("clan_public_source_boost", "pink", None),
        "BET" => ("clan_public_source_bet", "primary", None),
        "BET_TOP1" => ("clan_public_source_bet_top1", "primary", None),
        "BET_TOP2" => ("clan_public_source_bet_top2", "primary", None),
        "BET_TOP3" => ("clan_public_source_bet_top3", "primary", None),
        "DEBT" => ("clan_public_source_debt", "danger", None),
        "DROP" => ("clan_public_source_drop", "teal", None),
        "RPG_BOSS" => ("clan_public_source_rpg_boss", "fuchsia", None),
        "RPG_MOB" => ("clan_public_source_rpg_mob", "fuchsia", None),
        "RPG_QUEST" => ("clan_public_source_rpg_quest", "fuchsia", None),
        "RPG_RAID" => ("clan_public_source_rpg_raid", "fuchsia", None),
        "RPG_ITEM" => ("clan_public_source_rpg_item", "fuchsia", None),
        // Done once by one member: it stands out.
        "RPG_FIRST_KILL" => ("clan_public_source_rpg_first_kill", "gold", Some("award")),
        "RPG_FISHBOOK" => ("clan_public_source_rpg_fishbook", "teal", Some("fish")),
        "RPG_TOWER" => ("clan_public_source_rpg_tower", "fuchsia", None),
        "RPG_TOWER_CLAN" => ("clan_public_source_rpg_tower_clan", "fuchsia", None),
        // From before the origins were told apart.
        "RPG" => ("clan_public_source_rpg", "fuchsia", None),
        "DAILY_ALGO" => ("clan_public_source_daily_algo", "warning", None),
        _ => ("clan_public_source_xp", "sky", None),
    }
}

impl Member {
    fn of(participant: &Participant) -> Self {
        let points = |_| format!("{} XP", amount(participant.xp));
        Self {
            rank: participant
                .rank
                .map_or_else(|| "-".to_string(), |rank| rank.to_string()),
            podium: participant.rank.filter(|rank| (1..=3).contains(rank)),
            face: participant.person.face(),
            points: participant.rank.map(points),
        }
    }
}

fn card(clan: &Clan, answer: &Clans, found: Option<&Found>) -> ClanCard {
    let people: Vec<_> = match found {
        Some(found) => found
            .participants
            .iter()
            .filter(|one| one.clan_id.as_ref() == Some(&clan.id))
            .take(MEMBERS_SHOWN)
            .map(Member::of)
            .collect(),
        None => clan
            .top_participants
            .iter()
            .take(MEMBERS_SHOWN)
            .map(Member::of)
            .collect(),
    };
    let more = found
        .and_then(|found| found.match_counts.get(&clan.id))
        .map(|count| count - people.len() as i64)
        .filter(|more| *more > 0);
    // The points staked in open bets may never be owed: they aren't counted.
    let owed = answer
        .open_debts()
        .and_then(|debts| debts.clans.iter().find(|debts| debts.id == clan.id))
        .map(|debts| debts.total_debt - debts.total_engaged)
        .filter(|owed| *owed > 0.0)
        .map(amount);
    ClanCard {
        id: clan.id.clone(),
        name: clan.name.clone(),
        color: color_or_usual(clan.role_color.as_deref()),
        members: text_with(
            "clan_public_member_count",
            &[("n", &clan.member_count.to_string())],
        ),
        member_count: clan.member_count,
        points: amount(clan.total_xp),
        owed_badge: owed
            .as_deref()
            .map(|owed| text_with("clan_public_credit_badge", &[("amount", owed)])),
        owed,
        people,
        more: more.map(|more| text_with("clan_public_more_results", &[("n", &more.to_string())])),
    }
}

/// The clans in the order the bot gives them.
pub fn cards(answer: &Clans, found: Option<&Found>) -> Vec<ClanCard> {
    answer
        .clans
        .iter()
        .map(|clan| card(clan, answer, found))
        .collect()
}

fn score_row(score: &Score) -> ScoreRow {
    let (source, tone, icon) = source_of(&score.source);
    let credit = |credit| text_with("clan_public_credit_share", &[("amount", &amount(credit))]);
    ScoreRow {
        when: ago(&score.created_at),
        is_clan: score.is_clan,
        color: color_or_usual(score.clan_color.as_deref()),
        face: score.person.face(),
        clan: score.clan_name.clone().filter(|_| !score.is_clan),
        source: text(source),
        tone,
        icon,
        amount: signed(score.amount),
        is_loss: score.amount < 0.0,
        credit: (score.credit > 0.0).then(|| credit(score.credit)),
    }
}

/// The latest points, or those of who is looked for: among the latest first, then
/// what the search found.
pub fn rows(answer: &Clans, found: Option<&Found>, asked: &Asked) -> Vec<ScoreRow> {
    let recent = &answer.recent_scores;
    let (Some(found), Some(words)) = (found, asked.words()) else {
        return recent.iter().map(score_row).collect();
    };
    let kept: Vec<&Score> = recent
        .iter()
        .filter(|score| matches(&score.person, words))
        .collect();
    let others = found
        .scores
        .iter()
        .filter(|score| kept.iter().all(|known| known.id != score.id));
    kept.iter().copied().chain(others).map(score_row).collect()
}
