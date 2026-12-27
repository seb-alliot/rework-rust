//! The dialog of a match: its result, or the place of each in a lobby, then its
//! time and its place, which are set even before its players are known.
use std::borrow::Cow;

use runique::prelude::*;

use super::{
    answer::{Match, MatchKind, MatchStatus},
    labels::{in_time_field, match_number, text_of},
    phase_board::{Label, Painter},
    results::{DuelSide, duel_sides},
};
use tools::{
    forms::form_choices::SelectOption,
    writing::translated_texts::{text, text_with},
};

const LONGEST_PLACE: u32 = 80;

/// As `components/tournaments/match_form.html` takes it.
#[derive(Serialize)]
pub struct MatchForm {
    title: String,
    /// `BO3`.
    subtitle: String,
    /// Where closing leads.
    close: String,
    /// Why there is no result to enter, or where it comes from.
    note: Option<String>,
    duel: Vec<DuelSide>,
    results: String,
    lobby: Vec<LobbyPlace>,
    may_clear: bool,
    schedule: String,
    starts_at: String,
    place: String,
    longest_place: u32,
}

#[derive(Serialize)]
struct LobbyPlace {
    id: String,
    who: Label,
    label: String,
    options: Vec<SelectOption>,
}

impl MatchForm {
    /// `address`: where what changes the tournament is sent; `None` for a match nobody plays.
    pub fn of(played: &Match, painter: &Painter, address: &str, close: &str) -> Option<Self> {
        if played.status == MatchStatus::Bye {
            return None;
        }
        let is_known = matches!(played.status, MatchStatus::Ready | MatchStatus::Done);
        let is_duel = played.kind == MatchKind::Duel;
        let schedule = played.schedule.as_ref();
        Some(Self {
            title: if is_known {
                text_of("trn_result_title", &[("number", played.number)])
            } else {
                match_number(played.number)
            },
            subtitle: if is_duel {
                format!("BO{}", played.best_of)
            } else {
                String::new()
            },
            close: close.to_owned(),
            note: if !is_known {
                Some(text("trn_result_waiting"))
            } else {
                played.forfeit.then(|| text("trn_result_forfeit_hint"))
            },
            duel: if is_known && is_duel {
                duel_sides(played, painter, Some(address))
            } else {
                Vec::new()
            },
            results: format!("{address}/results/{}", played.path()),
            lobby: if is_known && !is_duel {
                lobby(played, painter)
            } else {
                Vec::new()
            },
            may_clear: played.status == MatchStatus::Done && !played.forfeit,
            schedule: format!("{address}/schedule/{}", played.path()),
            starts_at: schedule
                .and_then(|schedule| schedule.starts_at)
                .map(|date| in_time_field(&date, painter.zone()))
                .unwrap_or_default(),
            place: schedule
                .map(|schedule| schedule.place.clone())
                .unwrap_or_default(),
            longest_place: LONGEST_PLACE,
        })
    }
}

fn lobby(played: &Match, painter: &Painter) -> Vec<LobbyPlace> {
    let places = match &played.scores {
        Some(places) => Cow::Borrowed(places),
        None => Cow::Owned(usual_places(played)),
    };
    let tbd = text("trn_tbd");
    played
        .slots
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            let who = painter.label(slot.as_ref(), &tbd);
            LobbyPlace {
                id: format!("lobby-place-{index}"),
                label: text_with("trn_result_place_of", &[("name", &who.label)]),
                who,
                options: (1..=played.slots.len() as i64)
                    .map(|place| SelectOption {
                        value: place.to_string(),
                        label: text_of("trn_place", &[("place", place)]),
                        picked: places.get(index) == Some(&place),
                    })
                    .collect(),
            }
        })
        .collect()
}

/// In the order of the lobby, those who left at the end.
fn usual_places(played: &Match) -> Vec<i64> {
    let has_left = |slot: usize| {
        let entrant = played.slots.get(slot).and_then(Option::as_ref);
        entrant.is_some_and(|entrant| entrant.withdrawn)
    };
    let mut order: Vec<_> = (0..played.slots.len()).collect();
    order.sort_by_key(|slot| has_left(*slot));
    let mut places = vec![0; order.len()];
    for (place, slot) in (1..).zip(order) {
        places[slot] = place;
    }
    places
}
