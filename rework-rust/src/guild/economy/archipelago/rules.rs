//! What the size and the mood of a sea change: the numbers of the bot
//! (`archipelagoMap.ts`, `archipelagoEngine.ts`, `archipelagoFoes.ts`).
use runique::prelude::Serialize;

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub(super) enum Size {
    #[default]
    Small,
    Medium,
    Large,
}

pub(super) struct SizeRules {
    /// From the start to the edge, in cells.
    pub(super) radius: i32,
    pub(super) lairs: usize,
    /// Hits to give to each kraken.
    pub(super) kraken_lives: i64,
    pub(super) corsairs: u32,
    /// Goods to give for each step of the town.
    pub(super) town_steps: [i32; 3],
}

impl Size {
    pub(super) fn named(name: &str) -> Option<Self> {
        match name {
            "SMALL" => Some(Self::Small),
            "MEDIUM" => Some(Self::Medium),
            "LARGE" => Some(Self::Large),
            _ => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Small => "SMALL",
            Self::Medium => "MEDIUM",
            Self::Large => "LARGE",
        }
    }

    pub(super) fn rules(self) -> SizeRules {
        match self {
            Self::Small => SizeRules {
                radius: 17,
                lairs: 1,
                kraken_lives: 15,
                corsairs: 1,
                town_steps: [4, 10, 20],
            },
            Self::Medium => SizeRules {
                radius: 26,
                lairs: 2,
                kraken_lives: 18,
                corsairs: 2,
                town_steps: [10, 25, 50],
            },
            Self::Large => SizeRules {
                radius: 38,
                lairs: 3,
                kraken_lives: 24,
                corsairs: 3,
                town_steps: [20, 50, 100],
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub(super) enum Theme {
    Sunny,
    Ice,
    Mist,
    Coral,
    Fire,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum IslandKind {
    Village,
    Lighthouse,
    Treasure,
    Volcano,
    Ruins,
    Forest,
}

impl Theme {
    /// One the bot doesn't know is sunny.
    pub(super) fn named(name: &str) -> Self {
        match name {
            "ICE" => Self::Ice,
            "MIST" => Self::Mist,
            "CORAL" => Self::Coral,
            "FIRE" => Self::Fire,
            _ => Self::Sunny,
        }
    }

    /// The share of each kind of island, in the order they are dealt.
    pub(super) fn islands(self) -> [(IslandKind, f64); 6] {
        let (volcanoes, forests) = match self {
            Self::Fire => (0.25, 0.13),
            _ => (0.1, 0.28),
        };
        [
            (IslandKind::Village, 0.2),
            (IslandKind::Lighthouse, 0.12),
            (IslandKind::Treasure, 0.1),
            (IslandKind::Volcano, volcanoes),
            (IslandKind::Ruins, 0.2),
            (IslandKind::Forest, forests),
        ]
    }

    pub(super) fn cells_per_current(self) -> f64 {
        if self == Self::Ice { 24.0 } else { 60.0 }
    }

    pub(super) fn cells_per_wreck(self) -> f64 {
        if self == Self::Coral { 20.0 } else { 45.0 }
    }
}
