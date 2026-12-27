//! The texts of a page that never change: read once in each language, then lent to
//! every page that shows them.
use std::{
    collections::HashMap,
    sync::{LazyLock, PoisonError, RwLock},
};

use runique::translation::{Lang, current_lang};

use super::translated_texts::{Texts, text, texts};

/// Where a list is in the program, how long it is, and the language. Two lists are never
/// at the same place: neither is empty.
type Key = (usize, usize, Lang);

/// Never emptied: a program has as many lists as its code names.
static KEPT: LazyLock<RwLock<HashMap<Key, &'static Texts>>> = LazyLock::new(RwLock::default);

/// The same as `texts`, for the names a page always shows: a constant.
pub fn kept_texts(names: &'static [&'static str]) -> &'static Texts {
    kept((names.as_ptr().addr(), names.len()), || texts(names))
}

/// The same for several lists shown as one.
pub fn kept_lists(lists: &'static [&'static [&'static str]]) -> &'static Texts {
    let all = || lists.iter().flat_map(|names| texts(names)).collect();
    kept((lists.as_ptr().addr(), lists.len()), all)
}

/// The same for texts shown under other names: `(shown as, name)`.
pub fn kept_as(names: &'static [(&'static str, &'static str)]) -> &'static Texts {
    let all = || names.iter().map(|(key, name)| (*key, text(name))).collect();
    kept((names.as_ptr().addr(), names.len()), all)
}

pub(crate) fn kept(
    (address, length): (usize, usize),
    read: impl FnOnce() -> Texts,
) -> &'static Texts {
    let key = (address, length, current_lang());
    let known = KEPT.read().unwrap_or_else(PoisonError::into_inner);
    if let Some(texts) = known.get(&key) {
        return texts;
    }
    drop(known);
    let mut known = KEPT.write().unwrap_or_else(PoisonError::into_inner);
    known
        .entry(key)
        .or_insert_with(|| Box::leak(Box::new(read())))
}
