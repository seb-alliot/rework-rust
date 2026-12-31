//! Links that come back on themselves. Only « Pour chaque » repeats anything, within itself:
//! a loop drawn by hand is always a mistake.
// Bot: packages/shared/src/workflow/validate.ts, `findCycle`.
use runique::prelude::HashMap;

use crate::graph::Node;

/// The nodes each node leads to.
pub type Links<'a> = HashMap<&'a str, Vec<&'a str>>;

/// A node the links come back to. Walked without calling itself: nothing bounds the length
/// of what is sent.
pub fn first_in_loop<'a>(nodes: &'a [Node], links: &Links<'a>) -> Option<&'a str> {
    // Whether each node met is done with; it is on the way otherwise.
    let mut met: HashMap<&str, bool> = HashMap::new();
    for node in nodes {
        if met.contains_key(node.id.as_str()) {
            continue;
        }
        met.insert(&node.id, false);
        let mut way = vec![(node.id.as_str(), 0_usize)];
        while let Some((id, followed)) = way.last_mut() {
            let id = *id;
            let next = links.get(id).and_then(|next| next.get(*followed)).copied();
            *followed += 1;
            let Some(next) = next else {
                met.insert(id, true);
                way.pop();
                continue;
            };
            match met.get(next) {
                Some(false) => return Some(next),
                Some(true) => {}
                None => {
                    met.insert(next, false);
                    way.push((next, 0));
                }
            }
        }
    }
    None
}
