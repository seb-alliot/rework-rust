//! The values an attribute is sent with, brought back to what it may be.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::Value;

use base_writing::sent_values::{cut_text, number_in};

/// The longest text of an attribute.
pub(crate) const LONGEST: usize = 2000;

/// A text cut to `longest`, empty when it isn't one.
pub(crate) fn text(sent: &Value, longest: usize) -> &str {
    cut_text(sent.as_str().unwrap_or_default(), longest)
}

/// The value among `allowed`, else `usual`.
pub(crate) fn one_of<'a>(sent: &Value, allowed: &[&'a str], usual: &'a str) -> &'a str {
    let sent = sent.as_str();
    let found = allowed.iter().copied().find(|known| sent == Some(*known));
    found.unwrap_or(usual)
}

/// A whole number brought back within `limits`; `usual` for what isn't a number.
pub(crate) fn whole(sent: &Value, limits: RangeInclusive<i32>, usual: i32) -> i32 {
    let number = match sent {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => number_in(text),
        _ => None,
    };
    // A half goes up, as `Math.round` does.
    number.map_or(usual, |number| {
        let whole = (number + 0.5).floor();
        whole.clamp(f64::from(*limits.start()), f64::from(*limits.end())) as i32
    })
}
