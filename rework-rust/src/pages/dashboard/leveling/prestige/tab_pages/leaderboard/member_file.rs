//! The file of a member: their points and how they moved.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    avatar,
    bot_answers::{File, Move},
    days, named,
};
use crate::safe_color;
use guild_prestige::formulaires::MemberPoints;
use pages_core::dashboard::shared::writing::translated_texts::{
    day, number, signed, text, text_with,
};

/// The latest moves of points a file lists.
const MOVES_LISTED: usize = 8;

#[derive(Serialize)]
pub(super) struct MemberFile {
    /// To the same page, where their points are given and taken.
    pub(super) adjusts: String,
    pub(super) form: MemberPoints,
    pub(super) closes: String,
    /// `None` when the bot doesn't answer.
    pub(super) shown: Option<ShownFile>,
}

#[derive(Serialize)]
pub(super) struct ShownFile {
    pub(super) name: String,
    pub(super) avatar_url: Option<String>,
    pub(super) rank: String,
    pub(super) tier: String,
    pub(super) color: String,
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

impl ShownFile {
    pub(super) fn of(file: File, id: &str, zone: &Tz) -> Self {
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
