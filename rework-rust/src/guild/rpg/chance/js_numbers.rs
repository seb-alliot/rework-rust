//! The numbers of the game, rounded and written as JavaScript does: the bot
//! and the site must find the same ones from the same climb.
use runique::prelude::serde_json::Number;
use serde::{Serialize, Serializer};

/// The largest number below which every whole number is exact.
const EXACT: f64 = 9_007_199_254_740_992.0;

/// `Math.round`: a half goes up, even under zero, where `f64::round` goes
/// away from zero.
pub fn rounded(number: f64) -> f64 {
    let below = number.floor();
    if number - below >= 0.5 {
        below + 1.0
    } else {
        below
    }
}

/// `Math.floor` as a whole number, brought back within the limits of an `i32`.
pub fn floor_i32(number: f64) -> i32 {
    number.floor() as i32
}

/// `Math.round` as a whole number, brought back within the limits of an `i32`.
pub fn rounded_i32(number: f64) -> i32 {
    rounded(number) as i32
}

/// `Math.min(most, Math.max(least, number))`.
pub fn within(number: f64, least: f64, most: f64) -> f64 {
    most.min(least.max(number))
}

/// Writes a number as `JSON.stringify` does: `12`, not `12.0`.
pub fn as_js<S: Serializer>(number: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if number.fract() == 0.0 && number.abs() < EXACT {
        return serializer.serialize_i64(*number as i64);
    }
    // What isn't a number is written `null`.
    Number::from_f64(*number).serialize(serializer)
}

/// The same for a number that may be missing.
pub fn some_as_js<S: Serializer>(number: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error> {
    match number {
        Some(number) => as_js(number, serializer),
        None => serializer.serialize_none(),
    }
}

/// `Math.pow` with a whole exponent, squaring the base each time as Bun does
/// up to an exponent of 1000: `powf` and `powi` may end one digit away.
pub fn power(base: f64, mut exponent: i32) -> f64 {
    let mut square = base;
    let mut result = 1.0;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result *= square;
        }
        square *= square;
        exponent >>= 1;
    }
    result
}
