//! How the page names the formats, the phases, the rounds and the states of a
//! tournament.
use runique::{
    chrono::{DateTime, Utc},
    chrono_tz::Tz,
};

use super::answer::{Match, Phase, PhaseKind, Schedule, Stage, StageKind, Status};
use tools::writing::translated_texts::{day_and_time, text, text_with};

/// Its text, the text that says what it is, its icon.
pub fn kind_of(kind: PhaseKind) -> (&'static str, &'static str, &'static str) {
    match kind {
        PhaseKind::Single => ("trn_kind_single", "trn_kind_single_hint", "git-branch"),
        PhaseKind::Double => ("trn_kind_double", "trn_kind_double_hint", "git-branch"),
        PhaseKind::Groups => ("trn_kind_groups", "trn_kind_groups_hint", "users"),
        PhaseKind::Swiss => ("trn_kind_swiss", "trn_kind_swiss_hint", "swords"),
        PhaseKind::Points => ("trn_kind_points", "trn_kind_points_hint", "medal"),
        PhaseKind::Heats => ("trn_kind_heats", "trn_kind_heats_hint", "filter"),
    }
}

pub fn kind_name(kind: PhaseKind) -> String {
    text(kind_of(kind).0)
}

/// The text `name` and the numbers it takes.
pub fn text_of(name: &str, values: &[(&str, i64)]) -> String {
    let written: Vec<_> = values
        .iter()
        .map(|(key, value)| (*key, value.to_string()))
        .collect();
    let values: Vec<_> = written
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    text_with(name, &values)
}

/// `Phase 2` when it has no name.
pub fn phase_name(name: &str, index: usize) -> String {
    if name.trim().is_empty() {
        text_of("trn_phase_default_name", &[("number", index as i64 + 1)])
    } else {
        name.to_owned()
    }
}

/// `Swiss · 5 rounds · BO3`.
pub fn phase_summary(phase: &Phase) -> String {
    let mut parts = vec![kind_name(phase.kind)];
    match phase.kind {
        PhaseKind::Single => {}
        PhaseKind::Double => {
            if phase.grand_final_reset {
                parts.push(text("trn_summary_reset"));
            }
        }
        PhaseKind::Groups => {
            parts.push(text_of(
                "trn_summary_groups",
                &[("count", phase.group_count)],
            ));
            if phase.legs == 2 {
                parts.push(text("trn_summary_legs"));
            }
        }
        PhaseKind::Swiss if phase.rounds > 0 => {
            parts.push(text_of("trn_summary_rounds", &[("count", phase.rounds)]));
        }
        PhaseKind::Swiss => parts.push(text("trn_summary_rounds_auto")),
        PhaseKind::Points => parts.push(text_of(
            "trn_summary_points",
            &[("size", phase.lobby_size), ("games", phase.games)],
        )),
        PhaseKind::Heats => parts.push(text_of(
            "trn_summary_heats",
            &[("size", phase.lobby_size), ("keep", phase.keep)],
        )),
    }
    if !phase.kind.has_lobbies() && phase.best_of > 1 {
        parts.push(format!("BO{}", phase.best_of));
    }
    parts.join(" · ")
}

/// Its text, then its tone.
pub fn status_of(status: Status) -> (String, &'static str) {
    let (name, tone) = match status {
        Status::Draft => ("trn_status_draft", "neutral"),
        Status::Registration => ("trn_status_registration", "success"),
        Status::Running => ("trn_status_running", "primary"),
        Status::Finished => ("trn_status_finished", "warning"),
        Status::Cancelled => ("trn_status_cancelled", "danger"),
    };
    (text(name), tone)
}

pub fn vote_duration(minutes: i64) -> String {
    if minutes >= 60 {
        text_of("trn_vote_hours", &[("count", minutes / 60)])
    } else {
        text_of("trn_vote_minutes", &[("count", minutes)])
    }
}

/// The time and the place of a match; empty without either.
pub fn schedule_text(schedule: Option<&Schedule>, zone: &Tz) -> String {
    let Some(schedule) = schedule else {
        return String::new();
    };
    let date = schedule.starts_at.map(|date| day_and_time(&date, zone));
    match date {
        Some(date) if schedule.place.is_empty() => date,
        Some(date) => format!("{date} · {}", schedule.place),
        None => schedule.place.clone(),
    }
}

/// An instant as a field `datetime-local` holds it, on the clock of the server.
pub fn in_time_field(at: &DateTime<Utc>, zone: &Tz) -> String {
    at.with_timezone(zone).format("%Y-%m-%dT%H:%M").to_string()
}

/// `A` for the first group.
pub fn group_name(index: usize) -> String {
    let letter = char::from(b'A' + (index % 26) as u8);
    // The bot allows 32 groups: `A2` after `Z`.
    let letter = match index / 26 {
        0 => letter.to_string(),
        lap => format!("{letter}{}", lap + 1),
    };
    text_with("trn_stage_group", &[("letter", &letter)])
}

pub fn stage_title(stage: &Stage, kind: PhaseKind) -> String {
    match stage.id.as_str() {
        "W" if kind == PhaseKind::Double => text("trn_stage_winners"),
        "W" => text("trn_stage_bracket"),
        "L" => text("trn_stage_losers"),
        "GF" => text("trn_stage_grand_final"),
        "P3" => text("trn_stage_third_place"),
        "S" => text("trn_stage_swiss"),
        "P" => text("trn_stage_points"),
        "H" => text("trn_stage_heats"),
        group => group_name(
            group
                .get(1..)
                .and_then(|index| index.parse().ok())
                .unwrap_or_default(),
        ),
    }
}

/// The last rounds of the main bracket have their own names.
pub fn round_title(stage: &Stage, index: usize) -> String {
    let number = index as i64 + 1;
    let from_end = stage.rounds.len().saturating_sub(index + 1);
    let name = match (stage.kind, from_end) {
        (StageKind::Points, _) => return text_of("trn_round_game", &[("n", number)]),
        (StageKind::Heats, 0) => "trn_round_final_lobby",
        (StageKind::Bracket, 0) if stage.id == "W" => "trn_round_final",
        (StageKind::Bracket, 1) if stage.id == "W" => "trn_round_semis",
        (StageKind::Bracket, 2) if stage.id == "W" => "trn_round_quarters",
        _ => return text_of("trn_round_n", &[("n", number)]),
    };
    text(name)
}

pub fn match_number(number: i64) -> String {
    text_of("trn_match_number", &[("number", number)])
}

/// What is written beside a player of a duel: their sets, or their forfeit.
pub fn duel_mark(played: &Match, slot: usize) -> String {
    match &played.scores {
        Some(scores) => scores.get(slot).map(i64::to_string).unwrap_or_default(),
        None if played.forfeit && played.winner != Some(slot) => text("trn_forfeit"),
        None => String::new(),
    }
}
