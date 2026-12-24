//! What the member is doing in the studio: the phases as they write them, what
//! is open, and each step they take. It goes back and forth with the page.
use runique::prelude::*;

use super::{
    super::answer::{Phase, PhaseKind, Source, Tournament},
    phases::{Format, MOST_PHASES, within_limits},
};
use pages_core::dashboard::shared::writing::translated_texts::text;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub phases: Vec<Row>,
    /// The bricks and every setting, instead of the formats and the sentences.
    pub is_advanced: bool,
    /// The phase shown.
    pub shown: usize,
    /// How many players to imagine.
    pub sample: i64,
    pub guide: Guide,
}

/// A phase as it is written, before any limit.
#[derive(Clone, Deserialize, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub phase: Phase,
    /// The saved phase whose matches picked by hand it keeps: they name every
    /// player, too long for an address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<usize>,
}

impl Row {
    fn of(phase: Phase) -> Self {
        Self {
            phase: Phase {
                layout: None,
                ..phase
            },
            kept: None,
        }
    }
}

/// Three questions that pick a format.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Guide {
    pub is_open: bool,
    pub players: i64,
    pub is_duel: bool,
    pub everyone_several: bool,
    pub advised: Option<Format>,
}

impl State {
    pub fn starting(saved: Option<&Tournament>) -> Self {
        let phases = match saved {
            Some(saved) if !saved.phases.is_empty() => saved
                .phases
                .iter()
                .enumerate()
                .map(|(index, phase)| Row {
                    kept: phase.layout.is_some().then_some(index),
                    ..Row::of(phase.clone())
                })
                .collect(),
            _ => vec![Row::of(Phase::default())],
        };
        let shape = within_limits(phases.iter().map(|row| &row.phase));
        let sample = saved
            .map(|saved| saved.max_entrants)
            .filter(|places| *places > 0)
            .unwrap_or(super::USUAL_SAMPLES)
            .clamp(2, super::MOST_SAMPLES);
        Self {
            is_advanced: saved.is_some() && Format::of(&shape).is_none(),
            phases,
            shown: 0,
            sample,
            guide: Guide {
                is_open: false,
                players: sample,
                is_duel: true,
                everyone_several: false,
                advised: None,
            },
        }
    }

    /// The page may send anything: never too many phases, one at least, each
    /// after the one it takes its players from.
    pub fn take_care(&mut self) {
        self.phases.truncate(MOST_PHASES);
        if self.phases.is_empty() {
            self.phases.push(Row::of(Phase::default()));
        }
        for (index, row) in self.phases.iter_mut().enumerate() {
            row.phase.source.phase = row.phase.source.phase.filter(|from| *from < index);
        }
        self.shown = self.shown.min(self.phases.len() - 1);
    }

    /// `step`: `format.groups`, `kind.1.SWISS`, `branch.0.1.8`, `remove.1`,
    /// `until.1.8`, `show.1`, `advanced`, `simple`, `guide`, `advise`. Any other
    /// changes nothing. `players`: those of the preview.
    pub fn follow(&mut self, step: &str, players: i64) {
        let parts: Vec<_> = step.split('.').collect();
        let index = |at: usize| parts.get(at)?.parse::<usize>().ok();
        let place = |at: usize| parts.get(at)?.parse::<i64>().ok();
        match parts[0] {
            "advanced" => self.is_advanced = true,
            "simple" => self.is_advanced = false,
            "show" => {
                if let Some(shown) = index(1) {
                    self.shown = shown.min(self.phases.len() - 1);
                }
            }
            "guide" => {
                self.guide.is_open = !self.guide.is_open;
                self.guide.players = players;
                self.guide.advised = None;
            }
            "advise" => {
                let players = self.guide.players.max(2);
                let Guide {
                    is_duel,
                    everyone_several,
                    ..
                } = self.guide;
                let format = Format::advised(players, is_duel, everyone_several);
                self.apply(format, players);
                self.guide.advised = Some(format);
            }
            "format" => {
                let picked = Format::ALL
                    .into_iter()
                    .find(|format| parts.get(1) == Some(&format.id()));
                if let Some(format) = picked {
                    self.apply(format, players);
                }
            }
            "kind" => {
                let picked = PhaseKind::ALL
                    .into_iter()
                    .find(|kind| parts.get(2) == Some(&kind.id()));
                let row = index(1).and_then(|index| self.phases.get_mut(index));
                if let (Some(kind), Some(row)) = (picked, row)
                    && row.phase.kind != kind
                {
                    row.phase.kind = kind;
                    // Matches picked for another format mean nothing.
                    row.kept = None;
                }
            }
            "until" => {
                let row = index(1).and_then(|index| self.phases.get_mut(index));
                if let (Some(row), Some(last)) = (row, place(2)) {
                    row.phase.source.last = last;
                }
            }
            "branch" => {
                if let (Some(first), Some(last)) = (place(2), place(3)) {
                    self.branch(index(1), first, last);
                }
            }
            "remove" => {
                if let Some(index) = index(1) {
                    self.remove(index);
                }
            }
            _ => {}
        }
    }

    fn apply(&mut self, format: Format, players: i64) {
        let names = format.phase_names();
        self.phases = format
            .phases(players)
            .into_iter()
            .enumerate()
            .map(|(index, phase)| {
                let name = names.get(index).filter(|name| !name.is_empty());
                Row::of(Phase {
                    name: name.map(|name| text(name)).unwrap_or_default(),
                    ..phase
                })
            })
            .collect();
        self.shown = 0;
        self.sample = players.clamp(2, super::MOST_SAMPLES);
    }

    /// `from`: the phase its players come from, or the entrants.
    fn branch(&mut self, from: Option<usize>, first: i64, last: i64) {
        if self.phases.len() >= MOST_PHASES {
            return;
        }
        self.shown = self.phases.len();
        self.phases.push(Row::of(Phase {
            source: Source {
                phase: from.filter(|from| *from < self.shown),
                first,
                last,
            },
            ..Phase::default()
        }));
    }

    /// Those that took their players from it take them where it did.
    fn remove(&mut self, index: usize) {
        if self.phases.len() < 2 || index >= self.phases.len() {
            return;
        }
        let removed = self.phases.remove(index).phase.source;
        for row in &mut self.phases {
            let source = &mut row.phase.source;
            match source.phase {
                Some(from) if from == index => *source = removed.clone(),
                Some(from) if from > index => source.phase = Some(from - 1),
                _ => {}
            }
        }
        self.shown = index.saturating_sub(1);
    }
}
