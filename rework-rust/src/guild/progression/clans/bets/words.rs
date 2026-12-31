//! The texts of the bets, `y4_clanBet_*`, and why something asked of a bet isn't done.
use runique::{prelude::DbErr, translation::Lang};

use base_writing::{bot_texts::said_with, format::grouped_number};

/// The texts in one language.
#[derive(Clone, Copy)]
pub struct Words(pub Lang);

impl Words {
    pub fn say(self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.0, &format!("y4_clanBet_{name}"), values)
    }

    pub fn number(self, number: impl Into<i64>) -> String {
        grouped_number(number.into(), self.0.code())
    }

    pub(super) fn stop(self, name: &str, values: &[(&str, &str)]) -> Stopped {
        Stopped::Said(self.say(name, values))
    }

    /// [`Self::stop`] for the texts written without their mark.
    pub(super) fn refuse(self, name: &str, values: &[(&str, &str)]) -> Stopped {
        Stopped::Said(format!("❌ {}", self.say(name, values)))
    }
}

pub enum Stopped {
    /// What the member is told.
    Said(String),
    Database(DbErr),
}

impl From<DbErr> for Stopped {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}
