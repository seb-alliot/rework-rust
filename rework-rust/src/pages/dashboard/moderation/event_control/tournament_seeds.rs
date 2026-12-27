//! The seeds of a tournament, two of them exchanged at a time.
use runique::prelude::*;

use super::answer::{Entrant, Tournament};
use guild_events::formulaires::SeedSwap;
use tools::writing::translated_texts::text_with;

#[derive(Serialize)]
pub(super) struct Seeds {
    is_played: bool,
    /// Before the seed that is moved.
    swaps: String,
    form: SeedSwap,
    entrants: Vec<Seeded>,
}

#[derive(Serialize)]
struct Seeded {
    seed: i64,
    name: String,
    /// What its list is for, read out.
    label: String,
    /// `3. Name`, as the other lists offer it.
    choice: String,
}

impl Seeds {
    pub(super) fn of(tournament: &Tournament, address: &str, form: SeedSwap) -> Self {
        let mut entrants: Vec<&Entrant> = tournament.entrants.iter().collect();
        entrants.sort_by_key(|entrant| entrant.seed);
        Self {
            is_played: tournament
                .stages
                .iter()
                .flat_map(|stage| stage.rounds.iter().flatten())
                .any(|played| played.is_played()),
            swaps: format!("{address}/seeds"),
            form,
            entrants: entrants
                .into_iter()
                .map(|entrant| Seeded {
                    seed: entrant.seed,
                    name: entrant.name.clone(),
                    label: text_with("tn_swap_with", &[("name", &entrant.name)]),
                    choice: format!("{}. {}", entrant.seed, entrant.name),
                })
                .collect(),
        }
    }
}
