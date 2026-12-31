//! What the creatures of a server leave.
use runique::prelude::DbErr;

use entities_games::rpg_monster::Model as Monster;
use guild_economy::{
    creatures::known_monsters::Bestiary,
    formulaires::{DroppedItem, drops_in},
};
use guild_progression::players::Playing;

pub struct Looted {
    pub creature: Monster,
    pub drops: Vec<DroppedItem>,
}

pub trait Loots: Playing {
    /// Each creature in play, bosses included, by level, with what it may leave.
    fn loots(&self) -> impl Future<Output = Result<Vec<Looted>, DbErr>> + Send {
        async move {
            let known = Bestiary::<Monster>::complete(self.db(), self.data_id()).await?;
            let played = known.shown().filter(|creature| creature.enabled);
            Ok(played
                .map(|creature| Looted {
                    drops: drops_in(&creature.drops),
                    creature: creature.clone(),
                })
                .collect())
        }
    }
}

impl<P: Playing> Loots for P {}
