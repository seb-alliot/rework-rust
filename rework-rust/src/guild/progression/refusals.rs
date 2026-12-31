//! What the game refuses, said in the language of who asks: the bot and the site each
//! find the text under its key.
use runique::prelude::DbErr;

/// The key of a text of the bot, and what goes in it.
#[derive(Debug)]
pub struct Refusal {
    pub text: &'static str,
    pub values: Vec<(&'static str, String)>,
}

impl Refusal {
    pub fn of(text: &'static str, values: &[(&'static str, &str)]) -> Self {
        let values = values
            .iter()
            .map(|(name, value)| (*name, (*value).to_string()));
        Self {
            text,
            values: values.collect(),
        }
    }

    /// The same for the texts that hold numbers.
    pub fn counting(text: &'static str, values: &[(&'static str, i64)]) -> Self {
        let values = values
            .iter()
            .map(|(name, value)| (*name, value.to_string()));
        Self {
            text,
            values: values.collect(),
        }
    }

    /// The values, as the texts of the bot take them.
    pub fn values(&self) -> Vec<(&str, &str)> {
        let values = self.values.iter();
        values
            .map(|(name, value)| (*name, value.as_str()))
            .collect()
    }
}

/// Why an action of the game didn't happen.
#[derive(Debug)]
pub enum Stopped {
    Refused(Refusal),
    Database(DbErr),
}

impl From<Refusal> for Stopped {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<DbErr> for Stopped {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}
