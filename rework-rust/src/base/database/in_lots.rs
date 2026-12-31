//! A database takes so many values in a statement and no more.
use std::iter;

pub trait InLots<T> {
    /// Its rows, at most `size` at once. They are handed over, never copied.
    fn in_lots(self, size: usize) -> impl Iterator<Item = Vec<T>>;
}

impl<T> InLots<T> for Vec<T> {
    fn in_lots(self, size: usize) -> impl Iterator<Item = Vec<T>> {
        let mut rows = self.into_iter();
        iter::from_fn(move || {
            let lot: Vec<T> = rows.by_ref().take(size).collect();
            (!lot.is_empty()).then_some(lot)
        })
    }
}
