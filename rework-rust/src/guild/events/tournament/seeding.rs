//! The draws every tournament shares, as `@kotbo/shared`
//! (`tournaments/seeding.ts`): the order of the seeds, the matches of a group
//! and an even spread between groups.

/// The sets to win to take a best-of (3 gives 2).
pub(super) fn wins_needed(best_of: u32) -> u32 {
    best_of / 2 + 1
}

/// The size of the bracket that holds `entrants`: a power of two, 2 at least.
pub(in crate::guild) fn bracket_size(entrants: usize) -> usize {
    Ord::max(entrants, 2).next_power_of_two()
}

/// The usual order of the seeds (1-16, 8-9, 4-13…), so that the best ones
/// meet as late as possible.
pub(in crate::guild) fn seed_order(size: usize) -> Vec<usize> {
    let mut order = vec![1];
    while order.len() < size {
        let next = order.len() * 2;
        order = order
            .into_iter()
            .flat_map(|seed| [seed, next + 1 - seed])
            .collect();
    }
    order
}

/// Every match of a group of `members` players, day after day (circle
/// method), each as the two places of its players in the group.
pub(in crate::guild) fn round_robin(members: usize) -> Vec<Vec<(usize, usize)>> {
    let mut list: Vec<Option<usize>> = (0..members).map(Some).collect();
    if members % 2 == 1 {
        list.push(None);
    }
    let mut days = Vec::new();
    for _ in 1..list.len() {
        let pairs = (0..list.len() / 2)
            .filter_map(|at| list[at].zip(list[list.len() - 1 - at]))
            .collect();
        days.push(pairs);
        if let Some(last) = list.pop() {
            list.insert(1, last);
        }
    }
    days
}

/// Spreads a sorted list over `count` groups, there and back (A B C C B A…),
/// to even their level.
pub(in crate::guild) fn serpentine<T>(sorted: Vec<T>, count: usize) -> Vec<Vec<T>> {
    let mut groups: Vec<Vec<T>> = (0..count).map(|_| Vec::new()).collect();
    for (at, item) in sorted.into_iter().enumerate() {
        let lap = at / count;
        let place = at % count;
        let group = if lap % 2 == 1 {
            count - 1 - place
        } else {
            place
        };
        groups[group].push(item);
    }
    groups
}
