//! The ranking of who bets, over the settled bets of a season, and what its
//! podium earns: `packages/shared/src/clans/bets.ts`.
use runique::prelude::*;

/// What someone put in a settled bet, and what it brought them.
pub struct Outcome {
    pub user_id: String,
    pub engaged: i64,
    pub payout: i64,
    pub won: bool,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub user_id: String,
    pub wins: i64,
    pub losses: i64,
    /// What was won above the stakes, less the stakes lost.
    pub net_gain: i64,
    pub best_streak: i64,
    pub current_streak: i64,
}

/// What the three steps of the podium earn, in points.
#[derive(Clone, Copy)]
pub struct Bonuses(pub [i64; 3]);

/// Someone on the podium, in the order of the ranking.
pub struct Laureate {
    pub user_id: String,
    /// From 1 to 3. Those the ranking leaves equal share theirs.
    pub rank: usize,
    pub net_gain: i64,
    pub reward: i64,
}

/// The accounts of one member count as one: neither two wins for a bet, nor a
/// streak that grows with each account.
fn folded(outcomes: &[Outcome]) -> Vec<Outcome> {
    let mut members: Vec<Outcome> = Vec::new();
    for outcome in outcomes {
        let engaged = Ord::max(0, outcome.engaged);
        let payout = Ord::max(0, outcome.payout);
        match members.iter_mut().find(|m| m.user_id == outcome.user_id) {
            Some(member) => {
                member.engaged += engaged;
                member.payout += payout;
                member.won |= outcome.won;
            }
            None => members.push(Outcome {
                user_id: outcome.user_id.clone(),
                engaged,
                payout,
                won: outcome.won,
            }),
        }
    }
    members
}

/// The ranking over `bets`, given from the first settled to the last: a streak
/// follows the order of the verdicts.
pub fn of_bets(bets: &[Vec<Outcome>]) -> Vec<Standing> {
    let mut standings: HashMap<String, Standing> = HashMap::new();
    for outcome in bets.iter().flat_map(|bet| folded(bet)) {
        let standing = standings
            .entry(outcome.user_id.clone())
            .or_insert_with(|| Standing {
                user_id: outcome.user_id,
                ..Standing::default()
            });
        standing.net_gain += outcome.payout - outcome.engaged;
        if outcome.won {
            standing.wins += 1;
            standing.current_streak += 1;
            standing.best_streak = Ord::max(standing.best_streak, standing.current_streak);
        } else {
            standing.losses += 1;
            standing.current_streak = 0;
        }
    }
    let mut standings: Vec<Standing> = standings.into_values().collect();
    standings.sort_by(|a, b| {
        (b.net_gain, b.wins)
            .cmp(&(a.net_gain, a.wins))
            .then_with(|| a.user_id.cmp(&b.user_id))
    });
    standings
}

/// The podium: who ends the season with more than they staked. Those the
/// ranking leaves equal take their steps together and share what these earn, so
/// that no more than the three bonuses is ever given.
pub fn laureates(standings: &[Standing], Bonuses(steps): Bonuses) -> Vec<Laureate> {
    let winners: Vec<&Standing> = standings.iter().filter(|one| one.net_gain > 0).collect();
    let mut laureates = Vec::new();
    let mut step = 0;
    let equals = winners.chunk_by(|a, b| a.net_gain == b.net_gain && a.wins == b.wins);
    for group in equals {
        if step >= steps.len() {
            break;
        }
        let taken = Ord::min(group.len(), steps.len() - step);
        let pot: i64 = steps
            .iter()
            .skip(step)
            .take(taken)
            .map(|b| Ord::max(0, *b))
            .sum();
        let count = i64::try_from(group.len()).unwrap_or(i64::MAX);
        // What doesn't divide goes to the first of the group.
        let left_over = usize::try_from(pot % count).unwrap_or(0);
        laureates.extend(group.iter().enumerate().map(|(index, one)| Laureate {
            user_id: one.user_id.clone(),
            rank: step + 1,
            net_gain: one.net_gain,
            reward: pot / count + i64::from(index < left_over),
        }));
        step += taken;
    }
    laureates
}
