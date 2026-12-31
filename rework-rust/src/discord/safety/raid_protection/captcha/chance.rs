//! What is drawn from the system's own source: a code that can be guessed keeps nobody out.
use runique::prelude::tracing;

use discord_shared::checks::failures::Failed;

/// Letters and digits that can't be taken for one another: no I, O, 0 nor 1.
pub const SYMBOLS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// A whole number under `limit`.
pub fn below(limit: u32) -> Result<u32, Failed> {
    let drawn = getrandom::u32().map_err(|error| {
        tracing::error!(%error, "tirage du captcha impossible");
        Failed::Undelivered("tirage du captcha impossible")
    })?;
    Ok(drawn % limit.max(1))
}

/// A place in a list of `length`.
pub fn place_in(length: usize) -> Result<usize, Failed> {
    Ok(below(length as u32)? as usize)
}

pub fn code(symbols: &[u8], length: usize) -> Result<String, Failed> {
    (0..length)
        .map(|_| Ok(char::from(symbols[place_in(symbols.len())?])))
        .collect()
}
