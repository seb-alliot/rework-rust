//! What is ahead of each entrant, for the visitor who follows one of them: the
//! match to play, or the next one, even against `the winner of match 4`.
use runique::prelude::*;

use super::{Entrant, ZONE};
use crate::pages::dashboard::{
    community::tournaments::{
        answer::{Board, Match, MatchKind, MatchStatus, PhaseView, Stage, StageKind},
        labels::{schedule_text, text_of},
    },
    shared::translated_texts::{text, text_with},
};

/// As `js/pages/public_server/bracket.js` reads it.
#[derive(Serialize)]
pub struct Followed {
    choices: Vec<Choice>,
    /// By the id of the entrant.
    ahead: HashMap<String, Vec<String>>,
}

#[derive(Serialize)]
struct Choice {
    id: String,
    /// A team is found by its players too.
    name: String,
}

/// A place in a match.
type Seat<'a> = (&'a Match, usize);

impl Followed {
    pub(super) fn of(entrants: &[Entrant], board: &Board) -> Self {
        Self {
            choices: entrants
                .iter()
                .map(|entrant| Choice {
                    id: entrant.id.clone(),
                    name: if entrant.members.is_empty() {
                        entrant.name.clone()
                    } else {
                        format!("{} ({})", entrant.name, entrant.members.join(", "))
                    },
                })
                .collect(),
            ahead: entrants
                .iter()
                .map(|entrant| (entrant.id.clone(), ahead_of(board, &entrant.id)))
                .collect(),
        }
    }
}

fn ahead_of(board: &Board, id: &str) -> Vec<String> {
    let standing = board.standings.iter().find(|row| row.entrant.id == id);
    if standing.is_some_and(|row| row.entrant.withdrawn) {
        return vec![text("trn_follow_withdrawn")];
    }
    let ready: Vec<_> = board
        .agenda()
        .into_iter()
        .filter(|played| place_in(played, id).is_some())
        .map(|played| with_schedule(to_play(played, id), played))
        .collect();
    if !ready.is_empty() {
        return ready;
    }
    for view in &board.phases {
        let waiting = view
            .matches()
            .filter(|played| played.status == MatchStatus::Waiting)
            .find_map(|played| Some((played, place_in(played, id)?)));
        if let Some((played, place)) = waiting {
            let opponent = opponent(view, played, place);
            let number = played.number.to_string();
            let line = text_with(
                "trn_follow_next",
                &[("number", &number), ("opponent", &opponent)],
            );
            return vec![with_schedule(line, played)];
        }
    }
    vec![match standing.and_then(|row| row.placement) {
        Some(place) => text_of("trn_follow_out", &[("place", place)]),
        None => text("trn_follow_idle"),
    }]
}

fn place_in(played: &Match, id: &str) -> Option<usize> {
    played
        .slots
        .iter()
        .position(|slot| slot.as_ref().is_some_and(|entrant| entrant.id == id))
}

fn to_play(played: &Match, id: &str) -> String {
    let opponents: Vec<_> = played
        .slots
        .iter()
        .flatten()
        .filter(|entrant| entrant.id != id)
        .map(|entrant| entrant.name.as_str())
        .collect();
    text_with(
        "trn_follow_ready",
        &[
            ("number", &played.number.to_string()),
            ("opponents", &opponents.join(", ")),
        ],
    )
}

fn with_schedule(line: String, played: &Match) -> String {
    match schedule_text(played.schedule.as_ref(), &ZONE) {
        when if when.is_empty() => line,
        when => format!("{line} · {when}"),
    }
}

/// Who has the other place of a duel, or which match they come from.
fn opponent(view: &PhaseView, played: &Match, place: usize) -> String {
    let unknown = || text("trn_opponent_unknown");
    let Some(other) = 1usize.checked_sub(place) else {
        return unknown();
    };
    if played.kind != MatchKind::Duel {
        return unknown();
    }
    let known = played.slots.get(other).and_then(Option::as_ref);
    if let Some(entrant) = known.filter(|entrant| !entrant.placeholder) {
        return entrant.name.clone();
    }
    let leads_here = |seat: Option<Seat<'_>>| {
        seat.is_some_and(|(target, slot)| std::ptr::eq(target, played) && slot == other)
    };
    view.matches()
        .filter(|feeder| matches!(feeder.status, MatchStatus::Waiting | MatchStatus::Ready))
        .find_map(|feeder| {
            let name = if leads_here(seat_of_winner(view, feeder)) {
                "trn_opponent_winner"
            } else if leads_here(seat_of_loser(view, feeder)) {
                "trn_opponent_loser"
            } else {
                return None;
            };
            Some(text_of(name, &[("number", feeder.number)]))
        })
        .unwrap_or_else(unknown)
}

fn stage<'a>(view: &'a PhaseView, id: &str) -> Option<&'a Stage> {
    view.stages.iter().find(|stage| stage.id == id)
}

/// `round`: counted from 1.
fn seat<'a>(
    view: &'a PhaseView,
    id: &str,
    round: i64,
    position: i64,
    slot: i64,
) -> Option<Seat<'a>> {
    let round = usize::try_from(round).ok()?.checked_sub(1)?;
    let played = stage(view, id)?
        .rounds
        .get(round)?
        .iter()
        .find(|played| played.position == position)?;
    Some((played, usize::try_from(slot).ok()?))
}

/// Where the winner plays next; nowhere after a final or out of a bracket.
fn seat_of_winner<'a>(view: &'a PhaseView, played: &Match) -> Option<Seat<'a>> {
    let own = stage(view, &played.stage).filter(|stage| stage.kind == StageKind::Bracket)?;
    let Match {
        round, position, ..
    } = *played;
    let is_last = round == own.rounds.len() as i64;
    let halved = || seat(view, &played.stage, round + 1, position / 2, position % 2);
    match played.stage.as_str() {
        "W" if is_last => seat(view, "GF", 1, 0, 0),
        "W" => halved(),
        "L" if is_last => seat(view, "GF", 1, 0, 1),
        // An odd round is between those still there, whom the next one opposes to
        // the losers from above; an even one halves the bracket.
        "L" if round % 2 == 1 => seat(view, "L", round + 1, position, 0),
        "L" => halved(),
        // Played again only when who came from below won the first.
        "GF" => seat(view, "GF", round + 1, 0, 1),
        _ => None,
    }
}

/// Where the loser still plays: the losers' bracket or the match for the third
/// place.
fn seat_of_loser<'a>(view: &'a PhaseView, played: &Match) -> Option<Seat<'a>> {
    let own = stage(view, &played.stage).filter(|stage| stage.id == "W")?;
    let Match {
        round, position, ..
    } = *played;
    if stage(view, "P3").is_some() {
        let is_semi = round == own.rounds.len() as i64 - 1;
        return is_semi.then(|| seat(view, "P3", 1, 0, position)).flatten();
    }
    if stage(view, "L")?.rounds.is_empty() {
        return seat(view, "GF", 1, 0, 1);
    }
    if round == 1 {
        return seat(view, "L", 1, position / 2, position % 2);
    }
    // Those of the next rounds come in the opposite order, against rematches.
    let matches = own.rounds.get(usize::try_from(round).ok()? - 1)?.len() as i64;
    seat(view, "L", 2 * (round - 1), matches - 1 - position, 1)
}
