//! Groups, where everybody meets everybody.
use super::{
    Entrant, Match, Row, Stage, StageKind,
    play::{Input, Keys, Outcome, Play, Slot, picked_rooms},
    tally,
};
use guild_events::tournament::seeding::{round_robin, serpentine};

/// Plays the groups; the places are shared between them at equal rank.
pub fn play(play: &mut Play<'_>, input: &Input<'_>, group_count: i64, legs: i64) -> Outcome {
    let picked = picked_rooms(input, 2);
    let groups = picked.full_rooms().unwrap_or_else(|| {
        let most = Ord::max(1, input.entrants.len() / 2);
        let count = Ord::min(usize::try_from(group_count).unwrap_or(1), most);
        serpentine(input.entrants.to_vec(), count)
    });

    let mut stages: Vec<Stage> = Vec::new();
    let mut ranked: Vec<Vec<Entrant>> = Vec::new();
    for (at, members) in groups.into_iter().enumerate() {
        let id = format!("G{at}");
        // The return leg takes the same days again, places swapped.
        let mut days = round_robin(members.len());
        if legs == 2 {
            let back: Vec<Vec<(usize, usize)>> = days
                .iter()
                .map(|pairs| pairs.iter().map(|(one, two)| (*two, *one)).collect())
                .collect();
            days.extend(back);
        }
        let mut rounds: Vec<Vec<Match>> = Vec::new();
        for (day, pairs) in days.iter().enumerate() {
            let mut matches = Vec::new();
            for (position, (one, two)) in pairs.iter().enumerate() {
                let place = input.at(&id, day + 1, position);
                let (one, two) = (Slot::of(&members[*one]), Slot::of(&members[*two]));
                let duel = play.duel(place, &one, &two, input.phase.best_of);
                matches.push(duel.played);
            }
            rounds.push(matches);
        }
        let totals = tally::duels(rounds.iter().flatten());
        let mut order = members;
        order.sort_by(|one, two| tally::by_record(&totals, one, two));
        let table = order
            .iter()
            .enumerate()
            .map(|(at, entrant)| Row {
                entrant: entrant.clone(),
                rank: at + 1,
                tally: tally::tally_of_entrant(&totals, entrant),
                points: 0,
                buchholz: 0,
            })
            .collect();
        stages.push(Stage {
            id,
            kind: StageKind::Group,
            rounds,
            table: Some(table),
        });
        ranked.push(order);
    }

    let mut keys = Keys::new();
    let is_over = stages
        .iter()
        .flat_map(Stage::matches)
        .all(Match::is_settled);
    if !is_over {
        return Outcome {
            stages,
            keys,
            order: None,
            layout: picked.state,
        };
    }
    // All the first ones, then all the second ones… told apart by their record.
    let totals = tally::duels(stages.iter().flat_map(Stage::matches));
    let depth = ranked.iter().map(Vec::len).max().unwrap_or(0);
    let mut order = Vec::new();
    for rank in 0..depth {
        let mut equals: Vec<Entrant> = ranked
            .iter()
            .filter_map(|group| group.get(rank).cloned())
            .collect();
        for entrant in &equals {
            keys.insert(entrant.id.clone(), -(rank as i64));
        }
        equals.sort_by(|one, two| tally::by_record(&totals, one, two));
        order.extend(equals);
    }
    Outcome {
        stages,
        keys,
        order: Some(order),
        layout: picked.state,
    }
}
