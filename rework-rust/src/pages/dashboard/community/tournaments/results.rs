//! The matches to play, whose result is entered with one click, and what was
//! entered so far.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{Board, Change, History, Match, MatchKind, Registered},
    labels::{match_number, phase_name, round_title, schedule_text, stage_title},
    phase_board::{Label, Painter},
    sheet::Write,
};
use pages_core::dashboard::shared::writing::translated_texts::{day_and_time, text, text_with};

#[derive(Serialize)]
pub struct PlayTab {
    matches: Vec<ToPlay>,
    /// The last entries, for who may correct them.
    recent: Option<Recent>,
}

#[derive(Serialize)]
struct Recent {
    /// `None` when it can't be read.
    history: Option<HistoryRows>,
}

#[derive(Serialize)]
struct ToPlay {
    number: String,
    /// `Phase 2 · Group A · Round 1`.
    place: String,
    schedule: String,
    /// Where its time and its places are written; empty when it only shows.
    href: String,
    schedule_label: String,
    /// `None` in a lobby.
    duel: Option<Vec<DuelSide>>,
    /// The players of a lobby.
    players: String,
}

/// `components/tournaments/duel_sides.html`.
#[derive(Serialize)]
pub struct DuelSide {
    who: Label,
    /// The results it wins with.
    wins: Vec<Win>,
}

#[derive(Serialize)]
struct Win {
    label: String,
    aria_label: String,
    /// Where it is sent, and what: `2-1`.
    sends: String,
    score: String,
    is_picked: bool,
}

/// Each possible score is a button. `address`: where what changes the tournament
/// is sent, `None` when it only shows.
pub fn duel_sides(played: &Match, painter: &Painter, address: Option<&str>) -> Vec<DuelSide> {
    let tbd = text("trn_tbd");
    let need = played.need();
    played
        .slots
        .iter()
        .take(2)
        .enumerate()
        .map(|(side, slot)| {
            let who = painter.label(slot.as_ref(), &tbd);
            let wins = address.map_or_else(Vec::new, |address| {
                (0..need)
                    .map(|lost| {
                        let scores = if side == 0 {
                            [need, lost]
                        } else {
                            [lost, need]
                        };
                        let score = format!("{need}-{lost}");
                        Win {
                            aria_label: text_with(
                                "trn_play_wins_aria",
                                &[("score", &score), ("name", &who.label)],
                            ),
                            label: if need == 1 {
                                text("trn_result_wins")
                            } else {
                                score
                            },
                            sends: format!("{address}/results/{}/score", played.path()),
                            score: format!("{}-{}", scores[0], scores[1]),
                            is_picked: played.scores.as_deref() == Some(&scores[..]),
                        }
                    })
                    .collect()
            });
            DuelSide { who, wins }
        })
        .collect()
}

impl PlayTab {
    /// `recent`: the last entries, for who may see them.
    pub fn of(
        board: &Board,
        painter: &Painter,
        address: Option<String>,
        recent: Option<Option<HistoryRows>>,
    ) -> Self {
        let matches = board
            .agenda()
            .into_iter()
            .map(|played| ToPlay {
                number: match_number(played.number),
                place: place_of(board, played),
                schedule: schedule_text(played.schedule.as_ref(), painter.zone()),
                href: painter.match_href(played),
                schedule_label: text_with(
                    "trn_play_schedule",
                    &[("number", &played.number.to_string())],
                ),
                duel: (played.kind == MatchKind::Duel)
                    .then(|| duel_sides(played, painter, address.as_deref())),
                players: played
                    .slots
                    .iter()
                    .flatten()
                    .map(|entrant| entrant.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            })
            .collect();
        Self {
            matches,
            recent: recent.map(|history| Recent { history }),
        }
    }
}

/// The phase and the stage only when there are several.
fn place_of(board: &Board, played: &Match) -> String {
    let Some(view) = board.phases.get(played.phase) else {
        return String::new();
    };
    let mut parts = Vec::new();
    if board.phases.len() > 1 {
        parts.push(phase_name(&view.name, played.phase));
    }
    if let Some(stage) = view.stages.iter().find(|stage| stage.id == played.stage) {
        if view.stages.len() > 1 {
            parts.push(stage_title(stage, view.kind));
        }
        // The bot counts the rounds from one.
        let round = usize::try_from(played.round - 1).unwrap_or_default();
        parts.push(round_title(stage, round));
    }
    parts.join(" · ")
}

/// `components/tournaments/history.html`.
#[derive(Serialize)]
pub struct HistoryRows {
    rows: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    number: String,
    result: String,
    detail: String,
    is_undone: bool,
    /// Only the last one can be taken back.
    undo: Option<Write>,
}

impl HistoryRows {
    /// `address`: where what changes the tournament is sent.
    pub fn of(history: History, entrants: &[Registered], address: &str, zone: Tz) -> Self {
        let names: HashMap<_, _> = entrants
            .iter()
            .map(|entrant| (entrant.id.as_str(), entrant.name.as_str()))
            .collect();
        let last = history.changes.iter().position(|change| !change.undone);
        Self {
            rows: history
                .changes
                .iter()
                .enumerate()
                .map(|(index, change)| Entry {
                    number: match_number(change.match_number),
                    result: result_of(change, &names),
                    detail: detail_of(change, &zone),
                    is_undone: change.undone,
                    undo: (last == Some(index)).then(|| {
                        Write::new(
                            text("trn_history_undo"),
                            format!("{address}/history/{}/undo", change.id),
                        )
                    }),
                })
                .collect(),
        }
    }

    pub fn recent(mut self, most: usize) -> Self {
        self.rows.truncate(most);
        self
    }
}

/// `Ana 2-1 Bob` for a duel, `1. Ana, 2. Bob` for a lobby.
fn result_of(change: &Change, names: &HashMap<&str, &str>) -> String {
    if change.scores.is_empty() {
        return text("trn_history_cleared");
    }
    let name_of = |id: &String| names.get(id.as_str()).copied().unwrap_or("?");
    if change.kind == MatchKind::Duel {
        let scores: Vec<_> = change.scores.iter().map(i64::to_string).collect();
        let name = |side: usize| change.entrant_ids.get(side).map_or("?", name_of);
        return format!("{} {} {}", name(0), scores.join("-"), name(1));
    }
    let mut places: Vec<_> = change.scores.iter().zip(&change.entrant_ids).collect();
    places.sort_by_key(|(place, _)| **place);
    let places: Vec<_> = places
        .into_iter()
        .map(|(place, id)| format!("{place}. {}", name_of(id)))
        .collect();
    places.join(", ")
}

/// Who, when, and what became of it.
fn detail_of(change: &Change, zone: &Tz) -> String {
    let author = match change.changed_by.as_deref() {
        None => text("trn_history_votes"),
        Some("") => text("trn_history_someone"),
        Some(name) => name.to_owned(),
    };
    let mut parts = vec![author, day_and_time(&change.created_at, zone)];
    if !change.previous_scores.is_empty() && !change.scores.is_empty() {
        parts.push(text("trn_history_corrected"));
    }
    if change.undone {
        parts.push(text("trn_history_undone"));
    }
    parts.join(" · ")
}
