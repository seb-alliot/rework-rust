//! Who answers and mentions whom, and the groups it draws.
use std::cmp::Reverse;

use runique::prelude::*;

/// Beyond, the groups hardly move any more.
const ROUNDS: usize = 20;
/// Fewer members don't make a group.
pub(super) const SMALLEST_GROUP: usize = 3;

/// What two members said to each other.
pub(super) struct Link {
    pub a: usize,
    pub b: usize,
    pub weight: i64,
    pub replies: i64,
    pub mentions: i64,
    from_a: i64,
    from_b: i64,
}

impl Link {
    pub fn is_mutual(&self) -> bool {
        self.from_a > 0 && self.from_b > 0
    }
}

/// The author, who they answered or mentioned, the answers, the mentions.
pub(super) type Told = (String, String, i64, i64);

/// The members linked, and their links between places of `members`.
pub(super) struct Links {
    pub members: Vec<String>,
    pub links: Vec<Link>,
    /// The group each member is in, named after the place of one of its own.
    pub group_of: Vec<usize>,
}

/// A member talking with several groups.
pub(super) struct Bridge {
    pub member: usize,
    pub groups: usize,
    pub outside: i64,
}

impl Links {
    pub fn of(told: Vec<Told>) -> Self {
        let mut members: Vec<String> = told
            .iter()
            .flat_map(|(from, to, ..)| [from.clone(), to.clone()])
            .collect();
        members.sort_unstable();
        members.dedup();
        let mut links: Vec<Link> = Vec::new();
        let mut place_of: HashMap<(usize, usize), usize> = HashMap::new();
        for (from, to, replies, mentions) in told {
            let (Ok(from), Ok(to)) = (members.binary_search(&from), members.binary_search(&to))
            else {
                continue;
            };
            let (a, b) = (from.min(to), from.max(to));
            let place = *place_of.entry((a, b)).or_insert_with(|| {
                links.push(Link {
                    a,
                    b,
                    weight: 0,
                    replies: 0,
                    mentions: 0,
                    from_a: 0,
                    from_b: 0,
                });
                links.len() - 1
            });
            let link = &mut links[place];
            // An answer weighs more than a mention.
            let weight = replies * 2 + mentions;
            link.weight += weight;
            link.replies += replies;
            link.mentions += mentions;
            if from == a {
                link.from_a += weight;
            } else {
                link.from_b += weight;
            }
        }
        let group_of = groups_of(members.len(), &links);
        Self {
            members,
            links,
            group_of,
        }
    }

    /// The members of each group, by its name.
    pub fn groups(&self) -> HashMap<usize, Vec<usize>> {
        let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
        for (member, group) in self.group_of.iter().enumerate() {
            groups.entry(*group).or_default().push(member);
        }
        groups
    }

    /// What each member weighs in all their links.
    pub fn strengths(&self) -> Vec<i64> {
        let mut strengths = vec![0; self.members.len()];
        for link in &self.links {
            strengths[link.a] += link.weight;
            strengths[link.b] += link.weight;
        }
        strengths
    }

    /// The members between several groups, those of the most groups first.
    pub fn bridges(&self, groups: &HashMap<usize, Vec<usize>>) -> Vec<Bridge> {
        let is_real = |group: usize| {
            groups
                .get(&group)
                .is_some_and(|members| members.len() >= SMALLEST_GROUP)
        };
        let mut touched: Vec<(HashSet<usize>, i64)> = vec![(HashSet::new(), 0); self.members.len()];
        for link in &self.links {
            for (member, other) in [(link.a, link.b), (link.b, link.a)] {
                let group = self.group_of[other];
                if group != self.group_of[member] && is_real(group) {
                    touched[member].0.insert(group);
                    touched[member].1 += link.weight;
                }
            }
        }
        let mut bridges: Vec<Bridge> = touched
            .into_iter()
            .enumerate()
            .map(|(member, (touched, outside))| Bridge {
                member,
                groups: touched.len() + 1,
                outside,
            })
            .filter(|bridge| bridge.groups >= 3 || (bridge.groups == 2 && bridge.outside >= 5))
            .collect();
        bridges.sort_by_key(|bridge| Reverse((bridge.groups, bridge.outside)));
        bridges
    }
}

/// Each member takes the group they are the most tied to, round after round.
/// Always in the same order, so that the same links draw the same groups.
fn groups_of(members: usize, links: &[Link]) -> Vec<usize> {
    let mut neighbours: Vec<Vec<(usize, i64)>> = vec![Vec::new(); members];
    for link in links {
        neighbours[link.a].push((link.b, link.weight));
        neighbours[link.b].push((link.a, link.weight));
    }
    let mut order: Vec<usize> = (0..members).collect();
    order.sort_by_key(|member| (Reverse(neighbours[*member].len()), *member));
    let mut group_of: Vec<usize> = (0..members).collect();
    for _ in 0..ROUNDS {
        let mut has_changed = false;
        for member in &order {
            let mut ties: HashMap<usize, i64> = HashMap::new();
            for (other, weight) in &neighbours[*member] {
                *ties.entry(group_of[*other]).or_default() += weight;
            }
            // The members are in the order of their identifiers: at equal
            // ties, the first of them gives its name.
            let strongest = ties
                .into_iter()
                .max_by_key(|(group, weight)| (*weight, Reverse(*group)));
            if let Some((group, _)) = strongest
                && group != group_of[*member]
            {
                group_of[*member] = group;
                has_changed = true;
            }
        }
        if !has_changed {
            break;
        }
    }
    group_of
}
