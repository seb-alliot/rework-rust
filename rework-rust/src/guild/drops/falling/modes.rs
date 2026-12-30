//! The ways a drop is picked up.
use runique::chrono::TimeDelta;

use super::super::settings::{Amounts, ShownKind};

#[derive(Clone, Copy)]
pub(super) enum Mode {
    /// For the first to click.
    First,
    /// For the first few.
    Race,
    /// For everyone, for a time.
    Window,
}

impl Mode {
    /// Those the server left on.
    pub fn on(settings: &ShownKind<'_>) -> Vec<Self> {
        let modes = [Self::First, Self::Race, Self::Window].into_iter();
        modes
            .filter(|mode| mode.amounts(settings).enabled)
            .collect()
    }

    /// As the rows name it.
    pub fn name(self) -> &'static str {
        match self {
            Self::First => "FIRST",
            Self::Race => "RACE",
            Self::Window => "WINDOW",
        }
    }

    pub fn amounts<'a>(self, settings: &'a ShownKind<'_>) -> &'a Amounts {
        match self {
            Self::First => &settings.first,
            Self::Race => &settings.race.amounts,
            Self::Window => &settings.window.amounts,
        }
    }

    /// How many members may pick it up; 0 for as many as come.
    pub fn most_claims(self, settings: &ShownKind<'_>) -> i32 {
        match self {
            Self::First => 1,
            Self::Race => settings.race.winner_count,
            Self::Window => 0,
        }
    }

    /// How long it stays open, `lifetime` being the minutes the server leaves the others.
    pub fn lasts(self, settings: &ShownKind<'_>, lifetime: i32) -> TimeDelta {
        let minutes = match self {
            Self::Window => settings.window.duration_minutes,
            Self::First | Self::Race => lifetime,
        };
        TimeDelta::minutes(minutes.into())
    }
}
