//! The format drawn, with the board it gives.
use chrono_tz::Tz;
use runique::prelude::{serde_json, *};

use super::{
    advice::{Advice, Picker, Range, Sentence, plays},
    editor::Editor,
    phases, shows_registered,
};
use crate::{
    answer::{Detail, Entrant, Phase},
    labels::{kind_name, phase_name, text_of},
    phase_board::{BoardPicture, Painter},
    studio::{
        phases::{Flow, MOST_SAMPLES, within_limits},
        sample_board::SampleBoard,
        schema::SchemaPicture,
        settings::Setting,
        state::State,
    },
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// Players shown until enough have registered.
pub(super) const USUAL_SAMPLES: i64 = 8;

/// As `components/tournaments/format.html` takes it.
#[derive(Serialize)]
pub(super) struct FormatPicture {
    /// What the member is doing, in JSON.
    pub(super) state: String,
    /// The phases to save, in JSON.
    pub(super) phases: String,
    has_lobby_too_big: bool,
    pub(super) is_started: bool,
    pub(super) is_advanced: bool,
    pub(super) description: String,
    path: String,
    summary: String,
    advice: Vec<Advice>,
    picker: Option<Picker>,
    sentences: Vec<Sentence>,
    /// The bricks, when the format is made to measure.
    pub(super) schema: Option<SchemaPicture>,
    overlap: Option<String>,
    ranking_title: String,
    ranking: Vec<Range>,
    editor: Option<Editor>,
    preview: Preview,
}

#[derive(Serialize)]
struct Preview {
    title: String,
    hint: String,
    /// The phases to pick from, when there are several.
    phases: Vec<PreviewTab>,
    /// How many players to imagine, until enough have registered.
    samples: Option<Setting>,
    waits: bool,
    board: BoardPicture,
}

#[derive(Serialize)]
struct PreviewTab {
    label: String,
    is_shown: bool,
}

pub(super) fn preview_players(state: &State, saved: Option<&Detail>) -> Vec<Entrant> {
    match saved.filter(|_| shows_registered(saved)) {
        Some(detail) => detail
            .entrants
            .iter()
            .map(|entrant| Entrant {
                id: entrant.id.clone(),
                name: entrant.name.clone(),
                seed: entrant.seed,
                ..Entrant::default()
            })
            .collect(),
        None => (1..=state.sample.clamp(2, MOST_SAMPLES))
            .map(|seed| Entrant {
                id: format!("sample-{seed}"),
                name: text_of("trn_sample_player", &[("n", seed)]),
                seed,
                ..Entrant::default()
            })
            .collect(),
    }
}

/// What the format is drawn from.
pub(super) struct Drawing<'a> {
    pub(super) state: &'a State,
    pub(super) phases: &'a [Phase],
    pub(super) flow: &'a Flow,
    pub(super) is_started: bool,
}

impl FormatPicture {
    pub(super) fn of(state: &State, saved: Option<&Detail>, zone: Tz) -> Self {
        let layouts = |kept: Option<usize>| {
            let phases = &saved?.tournament.phases;
            phases.get(kept?)?.layout.clone()
        };
        let written: Vec<Phase> = state
            .phases
            .iter()
            .map(|row| Phase {
                layout: layouts(row.kept),
                ..row.phase.clone()
            })
            .collect();
        let phases = within_limits(written.iter());
        let players = preview_players(state, saved);
        let count = players.len() as i64;
        let flow = Flow::of(&phases, count);
        let board = SampleBoard::of(&phases, &players, &flow);
        let is_started = saved.is_some_and(|detail| detail.tournament.status.has_started());
        let drawing = Drawing {
            state,
            phases: &phases,
            flow: &flow,
            is_started,
        };
        let shown = state.shown.min(phases.len() - 1);
        let view = &board.phases[shown];
        let entrants = saved.map_or(&[][..], |detail| detail.entrants.as_slice());
        let has_registered = shows_registered(saved);
        let overlaps = flow.overlaps();
        let names = |indexes: &[usize]| {
            let names: Vec<_> = indexes
                .iter()
                .map(|index| phase_name(&phases[*index].name, *index))
                .collect();
            names.join(", ")
        };
        Self {
            state: written_as_json(state),
            phases: written_as_json(&phases),
            has_lobby_too_big: phases::has_lobby_too_big_for_votes(&phases),
            is_started,
            is_advanced: state.is_advanced,
            description: text(if state.is_advanced {
                "trn_phases_desc"
            } else {
                "trn_phases_desc_simple"
            }),
            path: drawing.path(),
            summary: text_of(
                "trn_summary_line",
                &[
                    ("players", count),
                    ("matches", board.matches as i64),
                    ("rounds", board.rounds as i64),
                ],
            ),
            advice: if is_started {
                Vec::new()
            } else {
                drawing.advice(count)
            },
            picker: (!state.is_advanced && !is_started).then(|| drawing.picker()),
            sentences: if state.is_advanced {
                Vec::new()
            } else {
                drawing.sentences()
            },
            schema: state
                .is_advanced
                .then(|| SchemaPicture::of(&phases, &flow, shown, &overlaps, is_started)),
            overlap: (state.is_advanced && !overlaps.is_empty())
                .then(|| text_with("trn_studio_overlap", &[("phases", &names(&overlaps))])),
            ranking_title: text_of("trn_studio_final_heading", &[("count", count)]),
            ranking: drawing.ranking(),
            editor: state.is_advanced.then(|| drawing.editor(shown)),
            preview: Preview {
                title: text_with(
                    "trn_studio_preview_heading",
                    &[("name", &phase_name(&phases[shown].name, shown))],
                ),
                hint: if has_registered {
                    text_of("trn_studio_preview_entrants", &[("count", count)])
                } else {
                    text("trn_studio_preview_sample")
                },
                phases: if state.is_advanced || phases.len() == 1 {
                    Vec::new()
                } else {
                    phases
                        .iter()
                        .enumerate()
                        .map(|(index, phase)| PreviewTab {
                            label: phase_name(&phase.name, index),
                            is_shown: index == shown,
                        })
                        .collect()
                },
                samples: (!has_registered).then(|| {
                    Setting::number(
                        "sample",
                        "trn_studio_sample_count",
                        state.sample,
                        (2, MOST_SAMPLES),
                    )
                }),
                waits: !view.known,
                board: Painter::new(entrants, zone, None).draw(view),
            },
        }
    }
}

fn written_as_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

impl Drawing<'_> {
    pub(super) fn name(&self, index: usize) -> String {
        phase_name(&self.phases[index].name, index)
    }

    pub(super) fn source_name(&self, phase: &Phase) -> String {
        phase.source.phase.map_or_else(
            || text("trn_studio_source_entrants"),
            |from| self.name(from),
        )
    }

    /// The way of the best ones: `32 players → Groups → 16 → Single elimination`.
    fn path(&self) -> String {
        let mut steps = vec![plays(&self.flow.entrants)];
        let mut node = &self.flow.entrants;
        let mut is_first = true;
        while let Some(route) = node.routes.iter().find(|route| route.places.first == 1) {
            node = &self.flow.phases[route.to];
            if !is_first {
                steps.push(node.plays.to_string());
            }
            steps.push(kind_name(self.phases[route.to].kind));
            is_first = false;
        }
        steps.join(" → ")
    }
}
