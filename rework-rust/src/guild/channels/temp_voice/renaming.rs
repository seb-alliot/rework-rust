//! How often a channel is renamed. Discord takes two new names in ten minutes and says
//! nothing beyond: it holds the request back, and the button would seem broken.
use base_writing::bot_texts::said_with;
use runique::{
    prelude::serde_json::{Value, json},
    translation::Lang,
};

pub const MOST_RENAMES: usize = 2;
const WINDOW_MS: i64 = 10 * 60 * 1000;
const MINUTE_MS: i64 = 60_000;

/// When a channel was last renamed, in milliseconds, the oldest first.
#[derive(Clone, Default)]
pub struct Renames(Vec<i64>);

/// What is left.
#[derive(Clone, Copy)]
pub enum Quota {
    Left(usize),
    /// Until then, in milliseconds.
    NoneUntil(i64),
}

impl Renames {
    /// As the database keeps them. A moment to come is left out: it would hold the button
    /// for good.
    pub(crate) fn read(saved: Option<&Value>, now: i64) -> Self {
        let saved = saved.and_then(Value::as_array).into_iter().flatten();
        let moments = saved.filter_map(moment).filter(|moment| *moment <= now);
        let mut renames = Self(moments.collect());
        renames.keep_recent(now);
        renames
    }

    pub(crate) fn to_json(&self) -> Value {
        json!(self.0)
    }

    fn keep_recent(&mut self, now: i64) {
        // One exactly ten minutes old no longer counts.
        self.0.retain(|moment| *moment > now - WINDOW_MS);
        self.0.sort_unstable();
    }

    pub fn note(&mut self, now: i64) {
        self.0.push(now);
        self.keep_recent(now);
    }

    pub fn quota(&self, now: i64) -> Quota {
        let recent = self.0.iter().filter(|moment| **moment > now - WINDOW_MS);
        let recent: Vec<i64> = recent.copied().collect();
        // Not the oldest: Discord may have let more through.
        match recent.len().checked_sub(MOST_RENAMES) {
            Some(holding) => Quota::NoneUntil(recent[holding] + WINDOW_MS),
            None => Quota::Left(MOST_RENAMES - recent.len()),
        }
    }
}

impl Quota {
    /// The text of the button.
    pub fn label(self, now: i64, lang: Lang) -> String {
        let most = MOST_RENAMES.to_string();
        match self {
            Self::Left(left) => said_with(
                lang,
                "panel_tempvoice_btn_rename",
                &[("left", &left.to_string()), ("max", &most)],
            ),
            Self::NoneUntil(moment) => {
                let left = Ord::max(moment - now, 0);
                // Rounded up: a button that can't be used never says zero.
                let minutes = Ord::max((left + MINUTE_MS - 1) / MINUTE_MS, 1).to_string();
                said_with(
                    lang,
                    "panel_tempvoice_btn_rename_cooldown",
                    &[("max", &most), ("minutes", &minutes)],
                )
            }
        }
    }
}

/// A moment kept in a JSON column, in milliseconds; `None` for anything else.
pub(crate) fn moment(saved: &Value) -> Option<i64> {
    let milliseconds = saved.as_f64().filter(|moment| *moment > 0.0)?;
    Some(milliseconds as i64)
}
