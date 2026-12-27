//! From the phases, the entrants and the results to the whole board.
use runique::prelude::HashMap;

use super::{
    Board, Entrant, LayoutState, PhaseView, SharedText, Stage, StageKind, Standing, Stored,
    elimination,
    flow::{Flow, Node},
    groups, lobbies, matches_of,
    phases::{Phase, Rules},
    play::{Input, Keys, Outcome, Play},
    swiss, tally,
};

fn run(play: &mut Play<'_>, input: &Input<'_>) -> Outcome {
    match &input.phase.rules {
        Rules::Single {
            final_best_of,
            third_place,
        } => elimination::single_elimination(play, input, *final_best_of, *third_place),
        Rules::Double {
            final_best_of,
            grand_final_reset,
        } => elimination::double(play, input, *final_best_of, *grand_final_reset),
        Rules::Groups { group_count, legs } => groups::play(play, input, *group_count, *legs),
        Rules::Swiss { rounds } => swiss::play(play, input, *rounds),
        Rules::Points {
            lobby_size,
            games,
            points,
        } => lobbies::play_points(play, input, *lobby_size, *games, points),
        Rules::Heats { lobby_size, keep } => lobbies::play_heats(play, input, *lobby_size, *keep),
    }
}

/// A phase of less than two players isn't played: its ranking is known at
/// once, when its players are.
fn idle(input: &Input<'_>, is_known: bool) -> Outcome {
    let ranked = input.entrants.iter().filter(|_| is_known);
    Outcome {
        stages: Vec::new(),
        keys: ranked.map(|one| (one.id.clone(), -one.seed)).collect(),
        order: is_known.then(|| input.entrants.to_vec()),
        layout: if input.phase.layout.is_some() {
            LayoutState::Ignored
        } else {
            LayoutState::Auto
        },
    }
}

/// The places kept for those who will qualify.
fn kept_places(phase: usize, count: usize) -> Vec<Entrant> {
    (1..=count)
        .map(|seed| Entrant {
            id: format!("?{phase}-{seed}").into(),
            name: "".into(),
            seed: seed as i64,
            placeholder: true,
            withdrawn: false,
        })
        .collect()
}

/// The places `first` and after of a ranking, numbered from 1.
fn slice(order: &[Entrant], first: i64, count: usize) -> Vec<Entrant> {
    let skipped = usize::try_from(first - 1).unwrap_or(0);
    order
        .iter()
        .skip(skipped)
        .take(count)
        .zip(1..)
        .map(|(entrant, seed)| Entrant {
            seed,
            ..entrant.clone()
        })
        .collect()
}

/// A phase that was played, or the entrants before any.
struct Ranking {
    keys: Keys,
    /// The keys of those who finished, the lowest first.
    finished: Vec<i64>,
    /// How many still play.
    playing: usize,
    order: Option<Vec<Entrant>>,
    /// The ranks of `order`, from 1.
    ranks: HashMap<SharedText, i64>,
}

impl Ranking {
    fn new(entrants: &[Entrant], keys: Keys, order: Option<Vec<Entrant>>) -> Self {
        let mut finished: Vec<i64> = entrants
            .iter()
            .filter_map(|entrant| keys.get(&entrant.id).copied())
            .collect();
        finished.sort_unstable();
        let ranks = order.iter().flatten().zip(1..);
        Self {
            playing: entrants.len() - finished.len(),
            finished,
            ranks: ranks
                .map(|(entrant, rank)| (entrant.id.clone(), rank))
                .collect(),
            keys,
            order,
        }
    }

    /// The first and the last place `id` may have, tied with its equals: after
    /// those who finished ahead, and those who still play, since they will.
    /// `None` while it plays itself.
    fn places(&self, id: &str) -> Option<(i64, i64)> {
        let key = self.keys.get(id)?;
        let below = self.finished.partition_point(|other| other < key);
        let up_to = self.finished.partition_point(|other| other <= key);
        let ahead = self.playing + self.finished.len() - up_to;
        let first = ahead as i64 + 1;
        Some((first, first + (up_to - below) as i64 - 1))
    }
}

struct Rankings<'a> {
    flow: &'a Flow,
    phases: Vec<Ranking>,
}

impl Rankings<'_> {
    /// The final place of `id`: the one in the last phase played, after the
    /// places taken before it. Those who leave for another phase finish ahead
    /// of those who stay. While a phase runs, a place that may still leave
    /// isn't known.
    fn place(&self, node: &Node, ranking: &Ranking, id: &str) -> Option<i64> {
        let places = ranking.places(id);
        if ranking.order.is_none() {
            let (place, last) = places?;
            let may_leave = node
                .routes
                .iter()
                .any(|route| route.places.first <= last && route.places.last >= place);
            return (!may_leave).then_some(node.base + place);
        }
        let rank = ranking.ranks.get(id).copied().unwrap_or(0);
        if let Some(route) = node.routes.iter().find(|route| route.places.hold(rank)) {
            let (node, ranking) = (&self.flow.phases[route.to], &self.phases[route.to]);
            return self.place(node, ranking, id);
        }
        let mut place = places.map_or(rank, |(place, _)| place);
        for route in node.sorted_routes() {
            if route.places.hold(place) {
                place = route.places.last + 1;
            }
        }
        Some(node.base + place)
    }
}

/// The points added over all the phases played for points.
fn points(views: &[PhaseView]) -> HashMap<&str, i64> {
    let mut points: HashMap<&str, i64> = HashMap::new();
    let stages = views.iter().flat_map(|view| &view.stages);
    let rows = stages
        .filter(|stage| stage.kind == StageKind::Points)
        .filter_map(|stage: &Stage| stage.table.as_ref())
        .flatten();
    for row in rows {
        *points.entry(&row.entrant.id).or_default() += row.points;
    }
    points
}

/// The whole board of a tournament.
pub fn build(phases: &[Phase], entrants: &[Entrant], results: &[Stored]) -> Board {
    let mut play = Play::with(results);
    let flow = Flow::of(phases, entrants.len());
    let mut registered = entrants.to_vec();
    registered.sort_by_key(|entrant| entrant.seed);

    let mut views: Vec<PhaseView> = Vec::new();
    let mut rankings = Rankings {
        flow: &flow,
        phases: Vec::new(),
    };
    for (index, phase) in phases.iter().enumerate() {
        let count = usize::try_from(flow.phases[index].plays).unwrap_or(0);
        let order = match phase.source.phase {
            Some(from) => rankings.phases[from].order.as_ref(),
            None => Some(&registered),
        };
        let players = match order {
            Some(order) => slice(order, phase.source.first, count),
            None => kept_places(index, count),
        };
        let is_known = players.iter().all(|entrant| !entrant.placeholder);
        let input = Input {
            index,
            phase,
            entrants: &players,
        };
        let outcome = if players.len() >= 2 {
            run(&mut play, &input)
        } else {
            idle(&input, is_known)
        };
        views.push(PhaseView {
            index,
            kind: phase.rules.kind(),
            name: phase.name.clone(),
            known: is_known,
            complete: outcome.order.is_some(),
            layout: outcome.layout,
            stages: outcome.stages,
            flow: flow.phases[index].clone(),
            entrants: players,
        });
        let ranking = Ranking::new(&views[index].entrants, outcome.keys, outcome.order);
        rankings.phases.push(ranking);
    }

    let everyone = Ranking::new(entrants, Keys::new(), Some(registered));
    let totals = tally::duels(matches_of(&views));
    let points = points(&views);
    let mut standings: Vec<Standing> = entrants
        .iter()
        .map(|entrant| {
            let tally = tally::tally_of_entrant(&totals, entrant);
            Standing {
                placement: rankings.place(&flow.entrants, &everyone, &entrant.id),
                wins: tally.wins,
                losses: tally.losses,
                sets_won: tally.sets_won,
                sets_lost: tally.sets_lost,
                points: points.get(entrant.id.as_str()).copied().unwrap_or(0),
                entrant: entrant.clone(),
            }
        })
        .collect();
    standings.sort_by(|one, two| {
        let place = |standing: &Standing| standing.placement.unwrap_or(0);
        Ord::cmp(&place(one), &place(two))
            .then_with(|| tally::by_record(&totals, &one.entrant, &two.entrant))
    });

    let complete = views.iter().all(|view| view.complete);
    let mut leaders = standings.iter().filter(|one| one.placement == Some(1));
    let champion = match (leaders.next(), leaders.next()) {
        (Some(leader), None) if complete => Some(leader.entrant.clone()),
        _ => None,
    };
    Board {
        phases: views,
        standings,
        champion,
        complete,
    }
}
