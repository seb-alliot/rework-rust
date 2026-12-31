//! The two ways to fight: a creature, led turn by turn, and a boss, which plays by itself.
use runique::prelude::*;

use super::{
    creatures::{AutomaticFight, Foe},
    outcome::{Battle, Wound},
    tolls::Toll,
    turn_by_turn::Bout,
};
use crate::shops::village_perks;
use entities_games::{rpg_monster::Model as Monster, rpg_profile::Model as Player};
use guild_economy::creatures::loot::Loot;
use guild_progression::{
    players::Playing,
    worth::{Belongings, Fighter},
};
use guild_rpg::{
    chance::{
        SeededRng,
        js_numbers::{rounded, rounded_i32},
    },
    fighters::duel::{Duel, DuelEnd, Side},
};

/// A tracked creature gives all its experience up to this many levels under the player.
const FULL_XP_GAP: i32 = 2;
const XP_LOST_PER_LEVEL: f64 = 0.15;
const LEAST_XP_SHARE: f64 = 0.25;

pub trait Armed: Playing {
    /// Their character, with everything they wear and learnt.
    fn armed(&self, character: &Player) -> impl Future<Output = Result<Fighter, DbErr>> + Send {
        async move {
            let players = std::slice::from_ref(character);
            let belongings = Belongings::of(self.db(), self.settings(), players).await?;
            Ok(belongings.fighter_of(character))
        }
    }
}

impl<P: Playing> Armed for P {}

/// A fight the player leads.
pub struct LedFight {
    pub bout: Bout,
    character: Player,
    creature: Monster,
    toll: Toll,
    is_tracked: bool,
}

impl LedFight {
    /// `character` as they were before paying `toll`.
    pub async fn begin(
        player: &impl Playing,
        character: Player,
        creature: Monster,
        toll: Toll,
        is_tracked: bool,
    ) -> Result<Self, DbErr> {
        let fighter = player.armed(&character).await?;
        Ok(Self {
            bout: Bout::new(fighter, Foe::of(&creature), character.health),
            character,
            creature,
            toll,
            is_tracked,
        })
    }
}

impl Battle for LedFight {
    fn character(&self) -> &Player {
        &self.character
    }

    fn creature(&self) -> &Monster {
        &self.creature
    }

    fn toll(&self) -> &Toll {
        &self.toll
    }

    fn dealt(&self) -> f64 {
        self.bout.dealt
    }

    fn taken(&self) -> f64 {
        self.bout.taken
    }

    fn wound(&self) -> Wound {
        Wound::By {
            change: rounded_i32(self.bout.change()),
            most: rounded_i32(self.bout.most_health()),
        }
    }

    fn wound_of_defeat(&self) -> Wound {
        Wound::Down
    }

    /// The village raises what was drawn, but not the coins of the item; a creature tracked
    /// from far above teaches less.
    async fn raised(&self, player: &impl Playing, loot: Loot) -> Result<Loot, DbErr> {
        let perks = village_perks(player, &self.character).await?;
        let share = if self.is_tracked {
            xp_share(self.character.level - self.creature.level)
        } else {
            1.0
        };
        let bonus = loot.drop.as_ref().map_or(0, |drop| drop.coin_bonus);
        let (xp, coins) = (loot.xp as f64, (loot.coins - bonus) as f64);
        Ok(Loot {
            xp: rounded(xp * (1.0 + perks.more_xp) * share) as i64,
            coins: rounded(coins * (1.0 + perks.more_coins)) as i64 + bonus,
            ..loot
        })
    }
}

/// What is left of the experience of a creature `gap` levels under the player.
fn xp_share(gap: i32) -> f64 {
    if gap <= FULL_XP_GAP {
        return 1.0;
    }
    LEAST_XP_SHARE.max(1.0 - XP_LOST_PER_LEVEL * f64::from(gap - FULL_XP_GAP))
}

/// A blow of a fight against a boss, as it is told.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub is_players: bool,
    pub damage: f64,
    pub is_critical: bool,
}

pub trait Retold {
    /// The blows, the first one first.
    fn blows(&self) -> Vec<Blow>;
}

impl Retold for DuelEnd<'_> {
    fn blows(&self) -> Vec<Blow> {
        let blows = self.turns.iter().map(|turn| Blow {
            is_players: turn.side == Side::First,
            damage: turn.damage,
            is_critical: turn.is_critical,
        });
        blows.collect()
    }
}

/// A boss fight, already played but not written yet.
pub struct BossFight {
    pub blows: Vec<Blow>,
    pub is_won: bool,
    /// What the player has left, and the most they may have.
    pub health: f64,
    pub most_health: f64,
    dealt: f64,
    taken: f64,
    character: Player,
    boss: Monster,
    toll: Toll,
}

impl BossFight {
    pub async fn play(
        player: &impl Playing,
        character: Player,
        boss: Monster,
        toll: Toll,
    ) -> Result<Self, DbErr> {
        let fighter = player.armed(&character).await?;
        let fight = AutomaticFight {
            fighter: &fighter,
            foe: Foe::of(&boss),
            health: f64::from(character.health),
        };
        let end = fight.run(&mut SeededRng::unguessable());
        Ok(Self {
            blows: end.blows(),
            is_won: end.second_health <= 0.0,
            health: end.first_health,
            most_health: fighter.statistics.max_health,
            dealt: end.dealt_by(Side::First),
            taken: end.dealt_by(Side::Second),
            character,
            boss,
            toll,
        })
    }
}

impl Battle for BossFight {
    fn character(&self) -> &Player {
        &self.character
    }

    fn creature(&self) -> &Monster {
        &self.boss
    }

    fn toll(&self) -> &Toll {
        &self.toll
    }

    fn dealt(&self) -> f64 {
        self.dealt
    }

    fn taken(&self) -> f64 {
        self.taken
    }

    // Bot: combatService.ts wrote the health the fight ended with, which undid a potion
    // drunk meanwhile.
    fn wound(&self) -> Wound {
        Wound::By {
            change: rounded_i32(self.health) - self.character.health,
            most: rounded_i32(self.most_health),
        }
    }
}
