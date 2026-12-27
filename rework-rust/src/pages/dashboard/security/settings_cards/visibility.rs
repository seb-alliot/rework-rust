//! The parts shown only when another field asks for them.
use runique::prelude::{serde_json::Value, *};

use super::{Card, Field, Row, values::Config};

/// `data-when` and `data-is`: shown only while the field `field` holds one of
/// `is`, or a number greater than `over` (`data-over`). `shown`: whether it is, as the page opens (`settle_visible_parts`); the script only
/// follows the changes.
#[derive(Serialize)]
pub struct When {
    pub field: &'static str,
    pub is: &'static str,
    pub over: Option<i64>,
    pub shown: bool,
}

pub const fn shown_when(field: &'static str, is: &'static str) -> Option<When> {
    Some(When {
        field,
        is,
        over: None,
        shown: true,
    })
}

/// Shown while the number `field` is greater than `over`.
pub const fn shown_over(field: &'static str, over: i64) -> Option<When> {
    Some(When {
        field,
        is: "",
        over: Some(over),
        shown: true,
    })
}

impl When {
    /// Whether `value`, that of its field, shows it.
    pub fn holds(&self, value: &str) -> bool {
        match self.over {
            Some(over) => value.parse().is_ok_and(|number: i64| number > over),
            None => self.is.split(' ').any(|is| is == value),
        }
    }

    pub fn follow(&mut self, value: &str) {
        self.shown = self.holds(value);
    }
}

/// What the parts of `cards` show as the page opens, by the saved values.
pub fn settle_visible_parts(cards: &mut [Card], config: &Config) {
    let value = |name: &str| match config.get(name) {
        Some(Value::String(value)) => value.clone(),
        Some(Value::Number(value)) => value.to_string(),
        Some(Value::Bool(true)) => "on".to_string(),
        _ => String::new(),
    };
    let settle = |when: &mut Option<When>| {
        if let Some(when) = when {
            when.follow(&value(when.field));
        }
    };
    for row in cards
        .iter_mut()
        .flat_map(|card| card.rows.iter_mut().chain(card.when_on.iter_mut()))
    {
        match row {
            Row::Fields { when, fields, .. } => {
                settle(when);
                for field in fields {
                    match field {
                        Field::Choice {
                            options,
                            helps,
                            when,
                            ..
                        } => {
                            settle(when);
                            options
                                .iter_mut()
                                .for_each(|option| settle(&mut option.when));
                            helps.iter_mut().for_each(|help| settle(&mut help.when));
                        }
                        Field::Number { when, .. } => settle(when),
                        Field::Range { helps, .. } => {
                            helps.iter_mut().for_each(|help| settle(&mut help.when))
                        }
                        _ => {}
                    }
                }
            }
            Row::Note { when, .. }
            | Row::Callout { when, .. }
            | Row::Switch { when, .. }
            | Row::Boxes { when, .. }
            | Row::Link { when, .. } => settle(when),
            Row::Chips {
                labels,
                warning,
                when,
                ..
            } => {
                settle(when);
                labels.iter_mut().for_each(|label| settle(&mut label.when));
                if let Some(warning) = warning {
                    settle(&mut warning.when);
                }
            }
        }
    }
}
