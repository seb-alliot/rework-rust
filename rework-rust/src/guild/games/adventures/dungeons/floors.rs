//! The floors of a dungeon: a boss of the bestiary each, by its name.
use runique::prelude::*;

use entities_games::rpg_monster::Model as Monster;
use guild_economy::creatures::known_monsters::Bestiary;
use guild_progression::players::Playing;

pub struct Floor<'a> {
    pub boss_name: &'a str,
    /// `None` once it left the bestiary.
    pub boss: Option<&'a Monster>,
}

/// The bosses of a server, those it switched off included: one taken out of the room of the
/// bosses still holds its floor, so a server may keep some for its dungeons.
pub struct Bosses(HashMap<String, Monster>);

impl Bosses {
    pub async fn of(player: &impl Playing) -> Result<Self, DbErr> {
        let known = Bestiary::<Monster>::complete(player.db(), player.data_id()).await?;
        let bosses = known.shown().filter(|one| one.is_boss);
        Ok(Self(
            bosses.map(|one| (one.name.clone(), one.clone())).collect(),
        ))
    }

    /// One floor for each name, from the first to the last.
    pub fn floors<'a>(&'a self, names: &'a [String]) -> Vec<Floor<'a>> {
        let floors = names.iter().map(|name| Floor {
            boss_name: name,
            boss: self.0.get(name),
        });
        floors.collect()
    }
}

pub trait Playable {
    /// Whether every floor has its boss.
    fn are_playable(&self) -> bool;
}

impl Playable for [Floor<'_>] {
    fn are_playable(&self) -> bool {
        !self.is_empty() && self.iter().all(|floor| floor.boss.is_some())
    }
}
