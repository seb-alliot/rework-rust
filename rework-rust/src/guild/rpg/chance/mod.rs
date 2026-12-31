//! The luck of the game, drawn from a number kept with each climb: playing an
//! action again can't draw a better loot.
pub mod js_numbers;

use base_security::crypto::random_bytes;
use js_numbers::floor_i32;

/// The mulberry32 generator, bit for bit the bot's (`seededRng.ts`).
#[derive(Clone, Debug)]
pub struct SeededRng {
    pub state: i32,
}

/// `>>>` of JavaScript, back in the signed numbers it computes with.
const fn shifted(number: i32, by: u32) -> i32 {
    (number.cast_unsigned() >> by).cast_signed()
}

impl SeededRng {
    pub const fn new(state: i32) -> Self {
        Self { state }
    }

    /// One nobody can guess, for what is drawn once and never again.
    pub fn unguessable() -> Self {
        Self::new(random_bytes::<4>().map_or(0, i32::from_le_bytes))
    }

    /// The next draw, from 0 included to 1 excluded.
    pub fn draw(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let state = self.state;
        let mut mixed = (state ^ shifted(state, 15)).wrapping_mul(1 | state);
        mixed = mixed.wrapping_add((mixed ^ shifted(mixed, 7)).wrapping_mul(61 | mixed)) ^ mixed;
        f64::from((mixed ^ shifted(mixed, 14)).cast_unsigned()) / 4_294_967_296.0
    }

    /// Whether an event of this chance happens.
    pub fn happens(&mut self, chance: f64) -> bool {
        self.draw() < chance
    }

    /// A whole number under `limit`.
    pub fn below(&mut self, limit: usize) -> usize {
        // A list never has more than some hundreds of entries.
        let limit = u32::try_from(limit).unwrap_or(u32::MAX);
        usize::try_from(floor_i32(self.draw() * f64::from(limit))).unwrap_or(0)
    }

    /// A whole number between the two, both included, whichever is the lowest.
    pub fn between(&mut self, one: i32, other: i32) -> i32 {
        let (lowest, highest) = (Ord::min(one, other), Ord::max(one, other));
        let choices = f64::from(highest) - f64::from(lowest) + 1.0;
        floor_i32(f64::from(lowest) + (self.draw() * choices).floor())
    }

    /// One of `items`, `None` when there is none.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let index = self.below(items.len());
        items.get(index)
    }

    /// One of a list that is never empty.
    pub fn one_of<T: Copy, const N: usize>(&mut self, items: [T; N]) -> T {
        const { assert!(N > 0) };
        items[self.below(N)]
    }

    /// One of `weights`, each as often as its weight.
    pub fn weighted<T: Copy>(&mut self, weights: &[(T, f64)]) -> Option<T> {
        // One by one from zero, as the bot adds them: the last digits of the
        // sum depend on the order.
        let total = weights.iter().fold(0.0, |sum, (_, weight)| sum + weight);
        let mut roll = self.draw() * total;
        for (choice, weight) in weights {
            roll -= weight;
            if roll < 0.0 {
                return Some(*choice);
            }
        }
        weights.last().map(|(choice, _)| *choice)
    }
}
