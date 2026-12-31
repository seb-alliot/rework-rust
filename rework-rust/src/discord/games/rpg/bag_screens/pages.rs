//! A list shown a page at a time: the bag and the shop.

/// A page, the first being zero.
pub struct Page<'a, T> {
    pub shown: &'a [T],
    pub number: i32,
    /// At least one, even for an empty list.
    pub count: i32,
}

pub trait Paged<T> {
    /// The page `asked`, the last one when the list got shorter meanwhile.
    fn page(&self, asked: i32, size: usize) -> Page<'_, T>;
}

impl<T> Paged<T> for [T] {
    fn page(&self, asked: i32, size: usize) -> Page<'_, T> {
        let count = Ord::max(1, self.len().div_ceil(size));
        let number = Ord::min(usize::try_from(asked).unwrap_or(0), count - 1);
        let as_shown = |number: usize| i32::try_from(number).unwrap_or(i32::MAX);
        Page {
            shown: self.chunks(size).nth(number).unwrap_or_default(),
            number: as_shown(number),
            count: as_shown(count),
        }
    }
}
