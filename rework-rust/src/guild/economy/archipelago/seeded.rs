//! The chance of a sea: a mulberry32 generator, the same draws as the bot from the same
//! seed (`utils/seededRng.ts`).

pub(super) struct Seeded(u32);

impl Seeded {
    pub(super) fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// The chance of one moment, `when`: the same for the whole server.
    pub(super) fn of_moment(seed: u32, salt: u32, when: &str) -> Self {
        let mixed = when.encode_utf16().fold(seed ^ salt, |mixed, letter| {
            (mixed ^ u32::from(letter)).wrapping_mul(0x0100_0193)
        });
        Self(mixed)
    }

    /// From 0 to 1, 1 left out.
    fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut mixed = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        mixed ^= mixed.wrapping_add((mixed ^ (mixed >> 7)).wrapping_mul(61 | mixed));
        f64::from(mixed ^ (mixed >> 14)) / 4_294_967_296.0
    }

    pub(super) fn below(&mut self, most: usize) -> usize {
        (self.draw() * most as f64) as usize
    }

    /// `None` when there is nothing to pick from: it counts as a draw all the same.
    pub(super) fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        let at = self.below(items.len());
        items.get(at).copied()
    }
}
