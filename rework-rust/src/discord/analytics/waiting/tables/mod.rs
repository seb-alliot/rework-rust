//! The tables what is counted goes to, and how a line adds to the one already there: two
//! bots write the same lines, so nothing is read before being written.
//!
//! Each belongs to its own server, even in a network (`LOCAL_MODELS` of
//! `networkScope.ts`).
pub mod bridges;
pub mod channels;
pub mod content;
pub mod conversations;
pub mod items;
pub mod mass_pings;
pub mod members;
pub mod servers;
pub mod words;

use std::{hash::Hash, ops::AddAssign};

use runique::prelude::*;
use sea_query::OnConflict;

use super::Waiting;
use discord_shared::server::counts::adding_up::sum;

/// The counts of one line, without what tells it from the others.
pub trait Counts: AddAssign + Default + PartialEq + Send + 'static {
    /// What tells the line from the others.
    type Key: Eq + Hash + Send;
    type Row: ActiveModelTrait + Send;

    /// Those that wait.
    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self>;

    fn row(&self, key: &Self::Key) -> Self::Row;

    /// What becomes of the line already there.
    fn on_conflict() -> OnConflict;
}

/// Adds each of the `counts` to the line that has the same `key`.
fn added_to<C: ColumnTrait>(key: &[C], counts: &[C]) -> OnConflict {
    let mut added = OnConflict::columns(key.iter().copied());
    for count in counts {
        added.value(*count, sum(*count));
    }
    added
}

/// Adds up two lines of the same key, count by count.
macro_rules! adds_up {
    ($counts:ident: $($count:ident),+) => {
        impl std::ops::AddAssign for $counts {
            fn add_assign(&mut self, more: Self) {
                $(self.$count += more.$count;)+
            }
        }
    };
}
use adds_up;
