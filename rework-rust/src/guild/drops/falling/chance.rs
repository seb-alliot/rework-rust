//! What is left to chance: when a drop falls, how, and what it holds.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::super::settings::{Amounts, ShownServerSettings};
use super::items::Item;
use base_security::crypto::random_bytes;

/// The most a drop gives, a jackpot included.
const HIGHEST_AMOUNT: i32 = 1_000_000;
/// Two drops of a server are never closer.
pub(super) const SHORTEST_GAP: TimeDelta = TimeDelta::minutes(5);

/// A whole number from 0, under `limit`.
fn below(limit: i64) -> Result<i64, DbErr> {
    let drawn = random_bytes::<8>()
        .ok_or_else(|| DbErr::Custom("aucun aléa pour tirer un drop".to_string()))?;
    let limit = u64::try_from(limit).unwrap_or(0).max(1);
    Ok((u64::from_le_bytes(drawn) % limit) as i64)
}

/// One of `choices`; `None` when there are none.
pub(super) fn one_of<T: Copy>(choices: &[T]) -> Result<Option<T>, DbErr> {
    let drawn = below(choices.len() as i64)?;
    Ok(choices.get(drawn as usize).copied())
}

/// When the next drop falls: between half and one and a half times the interval, so that
/// nobody can wait for it.
pub(super) fn next_fall(from: NaiveDateTime, interval: TimeDelta) -> Result<NaiveDateTime, DbErr> {
    let interval = interval.num_milliseconds();
    let wait = TimeDelta::milliseconds(interval / 2 + below(interval)?);
    Ok(from + wait.max(SHORTEST_GAP))
}

pub(super) fn amount(amounts: &Amounts) -> Result<i32, DbErr> {
    let more = below(i64::from(amounts.max_amount - amounts.min_amount) + 1)?;
    Ok(amounts.min_amount + more as i32)
}

pub(super) fn is_jackpot(server: &ShownServerSettings<'_>) -> Result<bool, DbErr> {
    Ok(server.drop_jackpot_enabled && below(server.drop_jackpot_chance.into())? == 0)
}

pub(super) fn jackpot_of(amount: i32, server: &ShownServerSettings<'_>) -> i32 {
    let amount = amount.saturating_mul(server.drop_jackpot_multiplier);
    amount.min(HIGHEST_AMOUNT)
}

/// One of the items, by their weights: those left aside don't lower the others' chances
/// against each other.
pub(super) fn weighed(items: Vec<(Item, i64)>) -> Result<Option<Item>, DbErr> {
    let mut left = below(items.iter().map(|(_, weight)| *weight).sum())?;
    let drawn = items.into_iter().find(|(_, weight)| {
        let is_drawn = left < *weight;
        left -= *weight;
        is_drawn
    });
    Ok(drawn.map(|(item, _)| item))
}
