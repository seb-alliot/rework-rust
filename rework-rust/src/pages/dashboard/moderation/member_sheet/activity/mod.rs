//! What the member weighs on the server over 90 days: `/members/{id}/summary`,
//! as the figures, the curve, the risk, the signals and the relations of the
//! sheet show it.
mod bot_answers;
mod relations;

use runique::prelude::*;

use pages_core::dashboard::shared::figures::tiles::KpiTile;
use pages_core::dashboard::shared::writing::translated_texts::{decimal, number, text_with};

pub use bot_answers::{Answer, Statistics, Summary};
pub use relations::{Curve, Relations, RiskCard};

/// What deserves the staff's attention, said in a few words.
#[derive(Serialize)]
pub struct Chip {
    label: String,
    icon: &'static str,
    tone: &'static str,
}

/// The figures « En bref ». `recorded`: the messages of the profile, for a
/// member without statistics.
pub fn tiles(
    summary: Option<Summary>,
    statistics: Option<&Statistics>,
    recorded: i64,
) -> Vec<KpiTile> {
    let summary = summary.unwrap_or_default();
    let nothing = Statistics::default();
    let known = statistics.unwrap_or(&nothing);
    let (activity, ranking) = (&known.activity, &known.ranking);
    let count = |name: &str, value: i64| text_with(name, &[("count", &value.to_string())]);
    let messages = statistics.map_or(recorded, |known| known.activity.total_messages);
    let voice_hours = (activity.total_voice_minutes / 6.0).round() / 10.0;
    let support = &summary.support;
    let community = &summary.community;
    let tiles = [
        Some(KpiTile::new(
            "mp_messages_90",
            number(messages),
            ranked(ranking.messages.rank, ranking.total_ranked_members),
        )),
        Some(KpiTile::new(
            "mp_voice_90",
            format!("{} h", decimal(voice_hours, 1)),
            ranked(ranking.voice.rank, 0),
        )),
        Some(KpiTile::new(
            "mp_active_days",
            activity.active_days.to_string(),
            text_with(
                "mp_streak",
                &[
                    ("current", &activity.current_streak.to_string()),
                    ("best", &activity.longest_streak.to_string()),
                ],
            ),
        )),
        summary.level.map(|level| {
            KpiTile::new(
                "mp_level",
                level.level.to_string(),
                format!("{} XP · {}", number(level.xp), ranked(level.rank, 0)),
            )
        }),
        Some(KpiTile::new(
            "mp_reputation",
            summary.reputation.received.to_string(),
            count("mp_rep_given", summary.reputation.given),
        )),
        summary.economy.map(|wallet| {
            KpiTile::new("mp_balance", number(wallet.balance), ranked(wallet.rank, 0))
        }),
        Some(KpiTile::new(
            "mp_invites",
            summary.invites.total.to_string(),
            count("mp_invites_stayed", summary.invites.still_here),
        )),
        Some(KpiTile::new(
            "mp_tickets",
            support.tickets.to_string(),
            match support.average_rating {
                Some(rating) => text_with("mp_tickets_rating", &[("rating", &decimal(rating, 2))]),
                None if support.open_tickets > 0 => count("mp_tickets_open", support.open_tickets),
                None => String::new(),
            },
        )),
        Some(KpiTile::new(
            "mp_contributions",
            (community.suggestions + community.forms).to_string(),
            count("mp_giveaways_won", community.giveaway_wins),
        )),
    ];
    tiles.into_iter().flatten().collect()
}

/// `12ᵉ sur 340`, or `12ᵉ` without a total; nothing for who isn't ranked.
fn ranked(rank: Option<i64>, total: i64) -> String {
    match rank {
        None | Some(0) => String::new(),
        Some(rank) if total > 0 => text_with(
            "mp_rank_of",
            &[("rank", &rank.to_string()), ("total", &number(total))],
        ),
        Some(rank) => text_with("mp_rank", &[("rank", &rank.to_string())]),
    }
}
