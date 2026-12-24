//! What the page says of a format: its advice and its sentences.
use runique::prelude::*;

use super::drawing::Drawing;
use crate::{
    answer::{Node, Places},
    labels::{kind_name, phase_name, text_of},
    studio::{
        phases::{Format, Trouble, troubles},
        schema::MiniSchema,
        settings::{Setting, own_settings},
        state::Guide,
    },
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// A setting that falls badly, and what solves it.
#[derive(Serialize)]
pub(super) struct Advice {
    text: String,
    action: String,
    pub(super) step: String,
}

#[derive(Serialize)]
pub(super) struct Picker {
    pub(super) guide: Guide,
    /// What the guide has just applied.
    pub(super) advised: Option<String>,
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
pub(super) struct Sentence {
    pub(super) number: usize,
    pub(super) name: String,
    who: String,
    pub(super) kind: String,
    settings: Vec<Setting>,
    pub(super) plays: String,
    is_short: bool,
}

/// Where some of the players end.
#[derive(Serialize)]
pub(super) struct Range {
    pub(super) places: String,
    from: String,
}

/// `5`, or `5-8`.
pub(super) fn short_range(places: Places) -> String {
    if places.first == places.last {
        places.first.to_string()
    } else {
        format!("{}-{}", places.first, places.last)
    }
}

pub(super) fn plays(node: &Node) -> String {
    text_of("trn_studio_plays", &[("count", node.plays)])
}

impl Drawing<'_> {
    pub(super) fn advice(&self, players: i64) -> Vec<Advice> {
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

    pub(super) fn picker(&self) -> Picker {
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

    pub(super) fn sentences(&self) -> Vec<Sentence> {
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
    pub(super) fn ranking(&self) -> Vec<Range> {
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
}
