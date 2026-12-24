//! The studio of a tournament: what it is on one side, its format on the other,
//! with the board it gives. The format is drawn here again after each change
//! (`studio_format`, asked by `tournament_studio.js`): what the member is doing
//! travels with it, nothing is saved before the button.
mod details;
mod phases;
mod sample_board;
mod schema;
mod settings;
mod state;

use chrono_tz::Tz;
use runique::prelude::serde_json;
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

pub use phases::next_power_of_two;

use super::{
    answer::{Detail, Entrant, Node, Phase, PhaseKind, Places},
    detail_of,
    labels::{kind_name, kind_of, phase_name, text_of},
    phase_board::{BoardPicture, Painter},
};
use crate::common::response::Failure;
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    member_visit::Visit,
    translated_texts::{Texts, text, text_with, texts},
};
use details::Details;
use phases::{Flow, Format, MOST_PHASES, MOST_SAMPLES, Trouble, troubles, within_limits};
use sample_board::SampleBoard;
use schema::{MiniSchema, SchemaPicture};
use settings::{Setting, own_settings};
use state::{Guide, State};

const TEMPLATE: &str = "pages/dashboard/community/tournament_format.html";
/// Players shown until enough have registered.
const USUAL_SAMPLES: i64 = 8;

/// What the format reads, on the page and when it is drawn again.
pub const FORMAT_TEXTS: &[&str] = &[
    "trn_col_buchholz",
    "trn_col_buchholz_hint",
    "trn_col_entrant",
    "trn_col_firsts",
    "trn_col_played",
    "trn_col_points",
    "trn_col_record",
    "trn_col_sets",
    "trn_field_kind",
    "trn_guide_close",
    "trn_guide_open",
    "trn_guide_players",
    "trn_guide_several",
    "trn_guide_several_no",
    "trn_guide_several_yes",
    "trn_guide_style",
    "trn_guide_style_duel",
    "trn_guide_style_ffa",
    "trn_guide_submit",
    "trn_guide_title",
    "trn_layout_ignored",
    "trn_mode_advanced",
    "trn_mode_simple",
    "trn_phase_add_hint",
    "trn_phase_waiting",
    "trn_phases_heading",
    "trn_presets_label",
    "trn_round_all_byes",
    "trn_round_next",
    "trn_round_previous",
    "trn_studio_preview_pick",
    "trn_studio_source_entrants",
    "trn_studio_source_heading",
    "trn_tab_standings",
    "trn_withdrawn",
];

/// As `components/tournaments/studio.html` takes it.
#[derive(Serialize)]
pub struct Studio {
    title: String,
    /// The one being changed.
    subtitle: String,
    is_started: bool,
    close: String,
    details: Details,
    /// Where the format is drawn again.
    draws_at: String,
    format: FormatPicture,
}

/// As `components/tournaments/format.html` takes it.
#[derive(Serialize)]
struct FormatPicture {
    /// What the member is doing, in JSON.
    state: String,
    /// The phases to save, in JSON.
    phases: String,
    has_lobby_too_big: bool,
    is_started: bool,
    is_advanced: bool,
    description: String,
    path: String,
    summary: String,
    advice: Vec<Advice>,
    picker: Option<Picker>,
    sentences: Vec<Sentence>,
    /// The bricks, when the format is made to measure.
    schema: Option<SchemaPicture>,
    overlap: Option<String>,
    ranking_title: String,
    ranking: Vec<Range>,
    editor: Option<Editor>,
    preview: Preview,
}

/// A setting that falls badly, and what solves it.
#[derive(Serialize)]
struct Advice {
    text: String,
    action: String,
    step: String,
}

#[derive(Serialize)]
struct Picker {
    guide: Guide,
    /// What the guide has just applied.
    advised: Option<String>,
    formats: Vec<FormatChoice>,
}

#[derive(Serialize)]
struct FormatChoice {
    id: &'static str,
    label: String,
    hint: String,
    is_picked: bool,
    schema: MiniSchema,
}

/// A phase in a few words, with only the settings that matter.
#[derive(Serialize)]
struct Sentence {
    number: usize,
    name: String,
    who: String,
    kind: String,
    settings: Vec<Setting>,
    plays: String,
    is_short: bool,
}

/// Where some of the players end.
#[derive(Serialize)]
struct Range {
    places: String,
    from: String,
}

/// Every setting of the phase shown.
#[derive(Serialize)]
struct Editor {
    kind_title: String,
    title: String,
    index: usize,
    kinds: Vec<KindChoice>,
    name: Setting,
    source: Vec<Setting>,
    source_hint: String,
    settings: Vec<Setting>,
    remove: Option<String>,
}

#[derive(Serialize)]
struct KindChoice {
    id: &'static str,
    label: String,
    hint: String,
    icon: &'static str,
    is_picked: bool,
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

/// What the studio starts from.
pub struct Start<'a> {
    /// `None` for a new one.
    pub saved: Option<&'a Detail>,
    pub channels: Vec<Choice>,
    pub roles: Vec<Choice>,
    pub address: &'a str,
    pub zone: Tz,
}

impl Studio {
    pub fn of(start: Start) -> Self {
        let saved = start.saved.map(|detail| &detail.tournament);
        let (close, draws_at) = match saved {
            Some(saved) => (
                format!("{}?t={}", start.address, saved.id),
                format!("{}/studio?edit={}", start.address, saved.id),
            ),
            None => (
                start.address.to_owned(),
                format!("{}/studio", start.address),
            ),
        };
        let state = State::starting(saved);
        Self {
            title: text(if saved.is_some() {
                "trn_edit_title"
            } else {
                "trn_create_title"
            }),
            subtitle: saved.map(|saved| saved.title.clone()).unwrap_or_default(),
            is_started: saved.is_some_and(|saved| saved.status.has_started()),
            draws_at,
            format: FormatPicture::of(&state, start.saved, start.zone),
            details: Details::of(
                saved,
                start.channels,
                start.roles,
                start.address,
                &start.zone,
            ),
            close,
        }
    }
}

#[derive(Deserialize)]
pub struct Changed {
    /// The tournament being changed, if it is saved.
    edit: Option<String>,
    /// In JSON.
    state: String,
    /// What the member just did, besides writing in a field.
    step: Option<String>,
}

#[derive(Serialize)]
struct FormatPage {
    format: FormatPicture,
    text: Texts,
}

/// `/dashboard/{guild_id}/tournaments/studio`: the format, after a change.
pub async fn studio_format(
    Extension(engine): Extension<AEngine>,
    changed: Result<Query<Changed>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let refused = |status: StatusCode| Ok(status.into_response());
    if !visit.member.access.can_manage_settings() {
        return refused(StatusCode::FORBIDDEN);
    }
    let Ok(Query(changed)) = changed else {
        return refused(StatusCode::BAD_REQUEST);
    };
    let Ok(mut state) = serde_json::from_str::<State>(&changed.state) else {
        return refused(StatusCode::BAD_REQUEST);
    };
    let saved = match changed.edit.as_deref() {
        None => None,
        Some(id) if !super::is_id(id) => return refused(StatusCode::BAD_REQUEST),
        // Its players and its matches picked by hand: without them, saving would
        // lose the latter.
        Some(id) => match detail_of(&visit, id).await {
            Some(detail) => Some(detail),
            None => return refused(StatusCode::BAD_GATEWAY),
        },
    };
    state.take_care();
    if let Some(step) = &changed.step {
        let players = preview_players(&state, saved.as_ref()).len() as i64;
        state.follow(step, players);
    }
    let zone = visit.timezone(&engine).await?;
    let page = FormatPage {
        format: FormatPicture::of(&state, saved.as_ref(), zone),
        text: texts(FORMAT_TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "drawn", &page).await)
}

/// Whether enough have registered to be shown.
fn shows_registered(saved: Option<&Detail>) -> bool {
    saved.is_some_and(|detail| detail.entrants.len() >= 2)
}

fn preview_players(state: &State, saved: Option<&Detail>) -> Vec<Entrant> {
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

/// `5`, or `5-8`.
fn short_range(places: Places) -> String {
    if places.first == places.last {
        places.first.to_string()
    } else {
        format!("{}-{}", places.first, places.last)
    }
}

fn plays(node: &Node) -> String {
    text_of("trn_studio_plays", &[("count", node.plays)])
}

/// What the format is drawn from.
struct Drawing<'a> {
    state: &'a State,
    phases: &'a [Phase],
    flow: &'a Flow,
    is_started: bool,
}

impl FormatPicture {
    fn of(state: &State, saved: Option<&Detail>, zone: Tz) -> Self {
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
    fn name(&self, index: usize) -> String {
        phase_name(&self.phases[index].name, index)
    }

    fn source_name(&self, phase: &Phase) -> String {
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

    fn advice(&self, players: i64) -> Vec<Advice> {
        troubles(self.phases, self.flow)
            .into_iter()
            .filter(|(_, trouble)| {
                // The only phase can't be removed.
                self.phases.len() > 1 || !matches!(trouble, Trouble::Empty)
            })
            .map(|(index, trouble)| {
                let name = self.name(index);
                let first = self.phases[index].source.first;
                let (key, values, last) = match trouble {
                    Trouble::Empty => ("trn_fix_empty", vec![("players", players)], None),
                    Trouble::UnevenGroups {
                        count,
                        groups,
                        last,
                    } => (
                        "trn_fix_uneven",
                        vec![("count", count), ("groups", groups)],
                        Some(last),
                    ),
                    Trouble::Byes { count, byes, last } => (
                        "trn_fix_byes",
                        vec![("count", count), ("byes", byes)],
                        Some(last),
                    ),
                };
                Advice {
                    // The name last: it is the member's own text.
                    text: text_of(key, &values).replace("{name}", &name),
                    action: last.map_or_else(
                        || text("trn_fix_remove"),
                        |last| text_of("trn_fix_apply", &[("count", last - first + 1)]),
                    ),
                    step: last.map_or_else(
                        || format!("remove.{index}"),
                        |last| format!("until.{index}.{last}"),
                    ),
                }
            })
            .collect()
    }

    fn picker(&self) -> Picker {
        let picked = Format::of(self.phases);
        let label = |format: Format| text(&format!("trn_preset_{}", format.id()));
        Picker {
            guide: self.state.guide.clone(),
            advised: self
                .state
                .guide
                .advised
                .map(|format| text_with("trn_guide_result", &[("format", &label(format))])),
            formats: Format::ALL
                .into_iter()
                .map(|format| FormatChoice {
                    id: format.id(),
                    label: label(format),
                    hint: text(&format!("trn_preset_{}_hint", format.id())),
                    is_picked: picked == Some(format),
                    schema: MiniSchema::of(&format.phases(16)),
                })
                .collect(),
        }
    }

    fn sentences(&self) -> Vec<Sentence> {
        self.phases
            .iter()
            .zip(&self.state.phases)
            .enumerate()
            .map(|(index, (phase, row))| {
                let node = &self.flow.phases[index];
                let (first, last) = (row.phase.source.first, row.phase.source.last);
                let is_everyone = phase.source.phase.is_none()
                    && phase.source.first == 1
                    && node.plays == self.flow.entrants.plays;
                let source = self.source_name(phase);
                let source_first = || Setting::source_first(index, first);
                let source_last = |label| Setting::source_last(index, label, last);
                let (who, mut settings) = if is_everyone {
                    let who = text_of("trn_sentence_all_entrants", &[("count", node.plays)]);
                    (who, Vec::new())
                } else if phase.source.first == 1 {
                    let label = text_with("trn_sentence_top", &[("source", &source)]);
                    (String::new(), vec![source_last(label)])
                } else {
                    (
                        text_with("trn_sentence_places", &[("source", &source)]),
                        vec![source_first(), source_last(text("trn_studio_source_last"))],
                    )
                };
                settings.extend(own_settings(&row.phase, index, true));
                Sentence {
                    number: index + 1,
                    name: phase_name(&phase.name, index),
                    who,
                    kind: kind_name(phase.kind),
                    settings: settings
                        .into_iter()
                        .map(|setting| setting.locked(self.is_started))
                        .collect(),
                    plays: plays(node),
                    is_short: node.plays < 2,
                }
            })
            .collect()
    }

    /// Where each one ends, in the order of the final ranking.
    fn ranking(&self) -> Vec<Range> {
        let entrants = self
            .flow
            .entrants
            .stops
            .iter()
            .map(|places| (*places, text("trn_studio_source_entrants")));
        let phases = self
            .flow
            .phases
            .iter()
            .enumerate()
            .flat_map(|(index, node)| {
                let name = self.name(index);
                node.stops.iter().map(move |places| (*places, name.clone()))
            });
        let mut ranges: Vec<_> = entrants.chain(phases).collect();
        ranges.sort_by_key(|(places, _)| places.first);
        ranges
            .into_iter()
            .map(|(Places { first, last }, from)| Range {
                places: if first == last {
                    text_of("trn_studio_place", &[("n", first)])
                } else {
                    text_of("trn_studio_places", &[("first", first), ("last", last)])
                },
                from,
            })
            .collect()
    }

    fn editor(&self, index: usize) -> Editor {
        let phase = &self.state.phases[index].phase;
        let number = index as i64 + 1;
        let titled = |name: &str| text_of(name, &[("number", number)]);
        let sources: Vec<_> = (0..index).map(|from| (from, self.name(from))).collect();
        let locked = |settings: Vec<Setting>| -> Vec<Setting> {
            settings
                .into_iter()
                .map(|setting| setting.locked(self.is_started))
                .collect()
        };
        Editor {
            kind_title: titled("trn_studio_kind_heading"),
            title: titled("trn_studio_settings_heading"),
            index,
            kinds: PhaseKind::ALL
                .into_iter()
                .map(|kind| {
                    let (label, hint, icon) = kind_of(kind);
                    KindChoice {
                        id: kind.id(),
                        label: text(label),
                        hint: text(hint),
                        icon,
                        is_picked: kind == phase.kind,
                    }
                })
                .collect(),
            name: Setting::name(index, &phase.name),
            source: locked(vec![
                Setting::source(index, self.phases[index].source.phase, sources),
                Setting::source_first(index, phase.source.first),
                Setting::source_last(index, text("trn_studio_source_last"), phase.source.last),
            ]),
            source_hint: text_of(
                "trn_studio_source_hint",
                &[("count", self.flow.phases[index].plays)],
            ),
            settings: locked(own_settings(phase, index, false)),
            remove: (!self.is_started && self.phases.len() > 1).then(|| titled("trn_phase_remove")),
        }
    }
}
