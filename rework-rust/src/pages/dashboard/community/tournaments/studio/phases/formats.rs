//! The formats ready to use.
use runique::prelude::*;

use crate::answer::{Phase, PhaseKind, Source};

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Single,
    Double,
    Groups,
    Swiss,
    Points,
    Heats,
    GoldSilver,
    Consolation,
}

impl Format {
    pub const ALL: [Self; 8] = [
        Self::Single,
        Self::Double,
        Self::Groups,
        Self::Swiss,
        Self::Points,
        Self::Heats,
        Self::GoldSilver,
        Self::Consolation,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Double => "double",
            Self::Groups => "groups",
            Self::Swiss => "swiss",
            Self::Points => "points",
            Self::Heats => "heats",
            Self::GoldSilver => "gold_silver",
            Self::Consolation => "consolation",
        }
    }

    /// The texts of the names it gives to its phases.
    pub fn phase_names(self) -> &'static [&'static str] {
        match self {
            Self::GoldSilver => &["", "trn_preset_gold_name", "trn_preset_silver_name"],
            Self::Consolation => &["", "trn_preset_consolation_name"],
            _ => &[],
        }
    }

    /// Set for this many players: groups, slices and qualified fall right.
    pub fn phases(self, players: i64) -> Vec<Phase> {
        let alone = |kind| vec![Phase::of(kind)];
        let (groups, qualified) = group_plan(players);
        let in_groups = Phase {
            group_count: groups,
            ..Phase::of(PhaseKind::Groups)
        };
        match self {
            Self::Single => alone(PhaseKind::Single),
            Self::Double => alone(PhaseKind::Double),
            Self::Points => alone(PhaseKind::Points),
            Self::Heats => alone(PhaseKind::Heats),
            Self::Groups => vec![in_groups, Phase::after_first(1, qualified)],
            Self::GoldSilver => vec![
                in_groups,
                Phase::after_first(1, qualified),
                Phase::after_first(qualified + 1, qualified * 2),
            ],
            Self::Swiss => vec![
                Phase::of(PhaseKind::Swiss),
                Phase {
                    best_of: 3,
                    ..Phase::after_first(1, if players >= 16 { 8 } else { 4 })
                },
            ],
            Self::Consolation => vec![Phase::of(PhaseKind::Single), Phase::after_first(5, 8)],
        }
    }

    /// The one these phases still have the shape of: their settings may change,
    /// not their number, their kinds or where they take their players.
    pub fn of(phases: &[Phase]) -> Option<Self> {
        let shape = |phases: &[Phase]| -> Vec<_> {
            phases
                .iter()
                .map(|phase| (phase.kind.id(), phase.source.phase, phase.source.first == 1))
                .collect()
        };
        let wanted = shape(phases);
        Self::ALL
            .into_iter()
            .find(|format| shape(&format.phases(16)) == wanted)
    }

    /// What the guide answers. `is_duel`: one against one, else several in the
    /// same game; `everyone_several`: a player who lost plays again.
    pub fn advised(players: i64, is_duel: bool, everyone_several: bool) -> Self {
        match (is_duel, everyone_several) {
            (false, true) => Self::Points,
            (false, false) => Self::Heats,
            (true, false) => Self::Single,
            (true, true) if players <= 16 => Self::Double,
            (true, true) if players <= 64 => Self::Groups,
            (true, true) => Self::Swiss,
        }
    }
}

impl Phase {
    pub fn of(kind: PhaseKind) -> Self {
        let usual = Self::default();
        Self {
            kind,
            lobby_size: if kind == PhaseKind::Heats {
                8
            } else {
                usual.lobby_size
            },
            ..usual
        }
    }

    /// A bracket of these places of the first phase.
    fn after_first(first: i64, last: i64) -> Self {
        Self {
            source: Source {
                phase: Some(0),
                first,
                last,
            },
            ..Self::default()
        }
    }
}

/// Groups of about four, a power of two of them so that the bracket that follows
/// falls right; then how many qualify.
fn group_plan(players: i64) -> (i64, i64) {
    let wanted = (players.max(4) / 4).min(32);
    let groups = 1 << wanted.ilog2();
    (groups, if groups == 1 { 4 } else { groups * 2 })
}
