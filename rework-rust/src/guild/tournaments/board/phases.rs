//! The phases of a tournament as the studio saved them: any value missing or
//! wrong becomes the usual one.
use std::ops::RangeInclusive;

use runique::prelude::{
    Serialize,
    serde_json::{Map, Value},
};

use base::common::web::sent_values::{cut_text, length, number, text};

const MOST_PHASES: usize = 8;
const MOST_ENTRANTS: i64 = 256;
const LONGEST_NAME: usize = 60;
const LONGEST_ID: usize = 64;
const BEST_OF: [f64; 4] = [1.0, 3.0, 5.0, 7.0];
const USUAL_POINTS: [i64; 7] = [10, 7, 5, 4, 3, 2, 1];
const MOST_POINT_PLACES: usize = 100;
const MOST_POINTS: i64 = 10_000;

/// The matches of a first round picked by hand: pairs, groups or lobbies of
/// entrants, `None` being a free pass.
pub type Layout = Vec<Vec<Option<String>>>;

/// Where the players of a phase come from: the places `first` to `last` of a
/// phase above, or of the entrants.
#[derive(Clone, Copy, Serialize)]
pub struct Source {
    pub phase: Option<usize>,
    pub first: i64,
    pub last: i64,
}

/// What each kind of phase is set with.
#[derive(Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Rules {
    Single {
        final_best_of: Option<i64>,
        third_place: bool,
    },
    Double {
        final_best_of: Option<i64>,
        /// The final is played again when the one from below wins it: the
        /// other had never lost.
        grand_final_reset: bool,
    },
    Groups {
        group_count: i64,
        /// 2 when each pair meets twice.
        legs: i64,
    },
    Swiss {
        /// 0 for as many as it takes to tell the players apart.
        rounds: i64,
    },
    Points {
        lobby_size: i64,
        games: i64,
        points: Vec<i64>,
    },
    Heats {
        lobby_size: i64,
        /// How many of each lobby go on.
        keep: i64,
    },
}

impl Rules {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Single { .. } => "SINGLE",
            Self::Double { .. } => "DOUBLE",
            Self::Groups { .. } => "GROUPS",
            Self::Swiss { .. } => "SWISS",
            Self::Points { .. } => "POINTS",
            Self::Heats { .. } => "HEATS",
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Phase {
    #[serde(flatten)]
    pub rules: Rules,
    pub name: String,
    pub best_of: i64,
    pub source: Source,
    pub layout: Option<Layout>,
}

/// A whole number brought back within `limits`, `usual` for anything else.
pub fn whole_number_within(value: Option<&Value>, limits: RangeInclusive<i64>, usual: i64) -> i64 {
    number(value)
        .filter(|number| number.fract() == 0.0)
        .map_or(usual, |number| {
            Ord::clamp(number as i64, *limits.start(), *limits.end())
        })
}

fn best_of(value: Option<&Value>) -> Option<i64> {
    number(value)
        .filter(|number| BEST_OF.contains(number))
        .map(|number| number as i64)
}

/// A number written as such and whole.
fn exact(value: &Value) -> Option<i64> {
    let number = value.as_f64().filter(|number| number.fract() == 0.0)?;
    Some(number as i64)
}

fn points(value: Option<&Value>) -> Vec<i64> {
    let points: Vec<i64> = value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(exact)
        .filter(|points| (0..=MOST_POINTS).contains(points))
        .take(MOST_POINT_PLACES)
        .collect();
    if points.is_empty() {
        USUAL_POINTS.to_vec()
    } else {
        points
    }
}

/// The shape only: whether it holds the entrants is told when it is played.
fn layout(value: Option<&Value>) -> Option<Layout> {
    let filled = |list: &Value| -> Option<Vec<Value>> {
        let list = list.as_array()?;
        let fits = (1..=MOST_ENTRANTS as usize).contains(&list.len());
        fits.then(|| list.clone())
    };
    let place = |id: Value| match id {
        Value::Null => Some(None),
        Value::String(id) if (1..=LONGEST_ID).contains(&length(&id)) => Some(Some(id)),
        _ => None,
    };
    filled(value?)?
        .iter()
        .map(|room| filled(room)?.into_iter().map(place).collect())
        .collect()
}

/// Always a phase above. Without any, everybody plays the first one, and the
/// `advance` first of the one before go on, as older tournaments were saved.
fn source(saved: &Map<String, Value>, index: usize, before: Option<&Value>) -> Source {
    let usual = if index == 0 {
        Source {
            phase: None,
            first: 1,
            last: MOST_ENTRANTS,
        }
    } else {
        let advance = before.and_then(|before| before.get("advance"));
        Source {
            phase: Some(index - 1),
            first: 1,
            last: whole_number_within(advance, 2..=MOST_ENTRANTS, 4),
        }
    };
    let Some(chosen) = saved
        .get("source")
        .filter(|chosen| chosen.is_object() || chosen.is_array())
    else {
        return usual;
    };
    let phase = match chosen.get("phase") {
        _ if index == 0 => None,
        Some(Value::Null) => None,
        from => from
            .and_then(exact)
            .and_then(|from| usize::try_from(from).ok())
            .filter(|from| *from < index)
            .or(usual.phase),
    };
    let first = whole_number_within(chosen.get("first"), 1..=MOST_ENTRANTS - 1, 1);
    Source {
        phase,
        first,
        last: whole_number_within(chosen.get("last"), first + 1..=MOST_ENTRANTS, usual.last),
    }
}

fn phase(saved: &Value, index: usize, before: Option<&Value>) -> Phase {
    let nothing = Map::new();
    let saved = saved.as_object().unwrap_or(&nothing);
    let is_on = |key: &str| saved.get(key) == Some(&Value::Bool(true));
    let count = |key: &str, limits, usual| whole_number_within(saved.get(key), limits, usual);
    let final_best_of = best_of(saved.get("finalBestOf"));
    let rules = match saved
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        "DOUBLE" => Rules::Double {
            final_best_of,
            grand_final_reset: is_on("grandFinalReset"),
        },
        "GROUPS" => Rules::Groups {
            group_count: count("groupCount", 1..=32, 2),
            legs: count("legs", 1..=2, 1),
        },
        "SWISS" => Rules::Swiss {
            rounds: count("rounds", 0..=15, 0),
        },
        "POINTS" => Rules::Points {
            lobby_size: count("lobbySize", 2..=100, 16),
            games: count("games", 1..=20, 3),
            points: points(saved.get("points")),
        },
        "HEATS" => {
            let lobby_size = count("lobbySize", 2..=100, 8);
            Rules::Heats {
                lobby_size,
                keep: count("keep", 1..=lobby_size - 1, lobby_size / 2),
            }
        }
        _ => Rules::Single {
            final_best_of,
            third_place: is_on("thirdPlace"),
        },
    };
    let is_in_lobbies = matches!(rules, Rules::Points { .. } | Rules::Heats { .. });
    Phase {
        name: cut_text(text(saved.get("name")), LONGEST_NAME).to_string(),
        best_of: best_of(saved.get("bestOf"))
            .filter(|_| !is_in_lobbies)
            .unwrap_or(1),
        source: source(saved, index, before),
        layout: layout(saved.get("layout")),
        rules,
    }
}

/// The phases of a tournament: at least one, whatever was saved.
pub fn read(saved: &Value) -> Vec<Phase> {
    let list = saved.as_array().map(Vec::as_slice).unwrap_or_default();
    if list.is_empty() {
        return vec![phase(&Value::Null, 0, None)];
    }
    list.iter()
        .take(MOST_PHASES)
        .enumerate()
        .map(|(index, saved)| {
            let before = index.checked_sub(1).and_then(|before| list.get(before));
            phase(saved, index, before)
        })
        .collect()
}
