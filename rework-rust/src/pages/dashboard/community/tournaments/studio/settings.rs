//! The settings of a phase, as fields: `components/tournaments/setting.html`
//! draws them, in a sentence or in the panel of the phase.
use runique::prelude::*;

use super::{
    super::{
        answer::{Phase, PhaseKind},
        labels::{phase_name, text_of},
    },
    phases::{BEST_OF, LONGEST_PHASE_NAME, MOST_ENTRANTS},
};
use pages_core::dashboard::shared::{
    forms::form_choices::SelectOption, writing::translated_texts::text,
};

#[derive(Serialize)]
pub struct Setting {
    id: String,
    /// Where it is in the state of the studio: `phases.0.source.last`.
    sets: String,
    label: String,
    hint: String,
    /// `number`, `choice`, `check`, `text` or `list`.
    kind: &'static str,
    value: String,
    min: i64,
    max: i64,
    options: Vec<SelectOption>,
    is_on: bool,
    /// What a checkbox sets, in JSON, when it is on, then when it is off.
    on: &'static str,
    off: &'static str,
    is_locked: bool,
}

impl Setting {
    fn new(sets: &str, label: String, kind: &'static str) -> Self {
        Self {
            id: format!("set-{}", sets.replace('.', "-")),
            sets: sets.to_owned(),
            label,
            hint: String::new(),
            kind,
            value: String::new(),
            min: 0,
            max: 0,
            options: Vec::new(),
            is_on: false,
            on: "true",
            off: "false",
            is_locked: false,
        }
    }

    pub fn number(sets: &str, label: &str, value: i64, (min, max): (i64, i64)) -> Self {
        Self {
            value: value.to_string(),
            min,
            max,
            ..Self::new(sets, text(label), "number")
        }
    }

    pub fn locked(self, is_locked: bool) -> Self {
        Self { is_locked, ..self }
    }

    fn hint(self, hint: &str) -> Self {
        Self {
            hint: text(hint),
            ..self
        }
    }

    pub fn name(index: usize, name: &str) -> Self {
        let label = text_of("trn_field_phase_name", &[("number", index as i64 + 1)]);
        Self {
            value: name.to_owned(),
            // Shown while it has none.
            hint: phase_name("", index),
            max: LONGEST_PHASE_NAME as i64,
            ..Self::new(&format!("phases.{index}.name"), label, "text")
        }
    }

    /// `sources`: the phases before it.
    pub fn source(index: usize, from: Option<usize>, sources: Vec<(usize, String)>) -> Self {
        let entrants = SelectOption {
            value: String::new(),
            label: text("trn_studio_source_entrants"),
            picked: from.is_none(),
        };
        let phases = sources.into_iter().map(|(phase, label)| SelectOption {
            value: phase.to_string(),
            label,
            picked: from == Some(phase),
        });
        let sets = format!("phases.{index}.source.phase");
        Self {
            options: std::iter::once(entrants).chain(phases).collect(),
            ..Self::new(&sets, text("trn_studio_source_field"), "choice")
        }
    }

    pub fn source_first(index: usize, first: i64) -> Self {
        let sets = format!("phases.{index}.source.first");
        Self::number(
            &sets,
            "trn_studio_source_first",
            first,
            (1, MOST_ENTRANTS - 1),
        )
    }

    pub fn source_last(index: usize, label: String, last: i64) -> Self {
        let sets = format!("phases.{index}.source.last");
        Self {
            label,
            ..Self::number(&sets, "trn_studio_source_last", last, (2, MOST_ENTRANTS))
        }
    }

    /// `same`: the text of no choice, when there may be none.
    fn best_of(sets: &str, label: &str, picked: Option<i64>, same: Option<&str>) -> Self {
        let same = same.map(|same| SelectOption {
            value: String::new(),
            label: text(same),
            picked: picked.is_none(),
        });
        let sets_to_play = BEST_OF.map(|sets| SelectOption {
            value: sets.to_string(),
            label: format!("BO{sets}"),
            picked: picked == Some(sets),
        });
        Self {
            options: same.into_iter().chain(sets_to_play).collect(),
            ..Self::new(sets, text(label), "choice")
        }
    }

    fn check(sets: &str, label: &str, is_on: bool) -> Self {
        Self {
            is_on,
            ..Self::new(sets, text(label), "check")
        }
    }
}

/// Those of its kind. `is_short`: only what matters in a sentence.
pub fn own_settings(phase: &Phase, index: usize, is_short: bool) -> Vec<Setting> {
    let at = |name: &str| format!("phases.{index}.{name}");
    let number = |name: &str, label: &str, value: i64, limits: (i64, i64)| {
        Setting::number(&at(name), label, value, limits)
    };
    let lobby_size = || {
        let size = phase.lobby_size;
        number("lobbySize", "trn_field_lobby_size", size, (2, 100))
    };
    let mut settings = match phase.kind {
        PhaseKind::Single | PhaseKind::Double => Vec::new(),
        PhaseKind::Groups => vec![number(
            "groupCount",
            "trn_field_group_count",
            phase.group_count,
            (1, 32),
        )],
        PhaseKind::Swiss => {
            let rounds = number("rounds", "trn_field_rounds", phase.rounds, (0, 15));
            vec![rounds.hint("trn_rounds_hint")]
        }
        PhaseKind::Points => vec![
            lobby_size(),
            number("games", "trn_field_games", phase.games, (1, 20)),
        ],
        PhaseKind::Heats => {
            let keep = number("keep", "trn_field_keep", phase.keep, (1, 99));
            vec![lobby_size(), keep.hint("trn_keep_hint")]
        }
    };
    if !phase.kind.has_lobbies() {
        settings.push(Setting::best_of(
            &at("bestOf"),
            "trn_field_best_of",
            Some(phase.best_of),
            None,
        ));
    }
    if phase.kind.is_bracket() {
        settings.push(Setting::best_of(
            &at("finalBestOf"),
            "trn_field_final_best_of",
            phase.final_best_of,
            Some("trn_best_of_same"),
        ));
    }
    if is_short {
        return settings;
    }
    match phase.kind {
        PhaseKind::Single => settings.push(Setting::check(
            &at("thirdPlace"),
            "trn_field_third_place",
            phase.third_place,
        )),
        PhaseKind::Double => settings.push(Setting::check(
            &at("grandFinalReset"),
            "trn_field_reset",
            phase.grand_final_reset,
        )),
        PhaseKind::Groups => settings.push(Setting {
            on: "2",
            off: "1",
            ..Setting::check(&at("legs"), "trn_field_legs", phase.legs == 2)
        }),
        PhaseKind::Points => {
            let points: Vec<_> = phase.points.iter().map(i64::to_string).collect();
            settings.push(Setting {
                value: points.join(", "),
                hint: text("trn_points_hint"),
                ..Setting::new(&at("points"), text("trn_field_points"), "list")
            });
        }
        PhaseKind::Swiss | PhaseKind::Heats => {}
    }
    settings
}
