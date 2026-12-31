//! The creatures a player may fight, and how each stands against them (`combatService.ts`,
//! `rpgBestiaryService.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::*;

use base_database::db::now;
use entities_games::{
    rpg_battle::{Column as Battle, Entity as Battles},
    rpg_monster::{Entity, Model as Monster},
    rpg_profile as player,
};
use guild_economy::creatures::known_monsters::Bestiary;
use guild_progression::{players::Playing, worth::Fighter};
use guild_rpg::{
    chance::SeededRng,
    characters::statistics::Statistics,
    fighters::{
        combatant::{Fights, of_monster},
        duel::Duel,
    },
};

/// The levels around that of the player where a creature is met by chance.
const LEVELS_BELOW: i32 = 2;
const LEVELS_ABOVE: i32 = 3;

/// How often a player beat a creature, and when last.
#[derive(Clone, Copy, Debug)]
pub struct Victories {
    pub count: i64,
    pub last: NaiveDateTime,
}

pub trait Wilds: Playing {
    /// The creature as the server plays with it: its own version of a shipped one. `None`
    /// when it is gone or switched off.
    fn creature(&self, id: &str) -> impl Future<Output = Result<Option<Monster>, DbErr>> + Send {
        async move {
            let (db, data_id) = (self.db(), self.data_id());
            let found = Entity::find_by_id(id).one(db).await?;
            let Some(found) = found.filter(|found| found.enabled) else {
                return Ok(None);
            };
            match found.guild_id.as_deref() {
                Some(owner) => Ok((owner == data_id).then_some(found)),
                None => {
                    let name = found.name.as_str();
                    let own = search!(Entity => GuildId eq data_id, Name eq name);
                    let own = own.first(db).await?;
                    Ok(Some(own.unwrap_or(found)).filter(|played| played.enabled))
                }
            }
        }
    }

    /// The bosses, or the others, that the server plays with, by level.
    fn creatures(
        &self,
        are_bosses: bool,
    ) -> impl Future<Output = Result<Vec<Monster>, DbErr>> + Send {
        async move {
            let known = Bestiary::<Monster>::complete(self.db(), self.data_id()).await?;
            let played = known.shown().filter(|one| one.enabled);
            let asked = played.filter(|one| one.is_boss == are_bosses);
            Ok(asked.cloned().collect())
        }
    }

    /// A creature met by chance around `level`, or the closest to it.
    fn encounter(&self, level: i32) -> impl Future<Output = Result<Option<Monster>, DbErr>> + Send {
        async move {
            let mut near = self.creatures(false).await?;
            let around = level - LEVELS_BELOW..=level + LEVELS_ABOVE;
            if near.iter().any(|one| around.contains(&one.level)) {
                near.retain(|one| around.contains(&one.level));
            } else {
                let gap = |one: &Monster| one.level.abs_diff(level);
                let closest = near.iter().map(gap).min();
                near.retain(|one| Some(gap(one)) == closest);
            }
            Ok(SeededRng::unguessable().pick(&near).cloned())
        }
    }

    /// The creature they track from now on, or none any more.
    fn track(&self, creature_id: Option<&str>) -> impl Future<Output = Result<(), DbErr>> + Send {
        async move {
            let tracked = creature_id.map(ToString::to_string);
            player::Entity::update_many()
                .col_expr(player::Column::TrackedMonsterId, Expr::value(tracked))
                .col_expr(player::Column::UpdatedAt, Expr::value(now()))
                .filter(player::Column::GuildId.eq(self.data_id()))
                .filter(player::Column::UserId.eq(self.user_id()))
                .exec(self.db())
                .await?;
            Ok(())
        }
    }

    /// Their victories over each of `creature_ids`; those they never beat are left out.
    fn victories_over(
        &self,
        creature_ids: Vec<&str>,
    ) -> impl Future<Output = Result<HashMap<String, Victories>, DbErr>> + Send {
        async move {
            let beaten: Vec<(String, i64, NaiveDateTime)> = search!(Battles =>
                GuildId eq self.data_id(), UserId eq self.user_id(), Won eq true,
                MonsterId in (creature_ids))
            .into_select()
            .select_only()
            .column(Battle::MonsterId)
            .column_as(Battle::Id.count(), "count")
            .column_as(Battle::CreatedAt.max(), "last")
            .group_by(Battle::MonsterId)
            .into_tuple()
            .all(self.db())
            .await?;
            let beaten = beaten.into_iter();
            Ok(beaten
                .map(|(id, count, last)| (id, Victories { count, last }))
                .collect())
        }
    }
}

impl<P: Playing> Wilds for P {}

/// A creature, seen by who may fight it.
pub trait Prey {
    /// Its emoji and its name.
    fn signed(&self) -> String;

    /// Whether a player of `level` may track it: neither a boss nor stronger than them.
    fn may_be_tracked_at(&self, level: i32) -> bool;

    /// When a boss beaten at `last` comes back; `None` once it is there.
    fn rests_until(&self, last: NaiveDateTime) -> Option<NaiveDateTime>;
}

impl Prey for Monster {
    fn signed(&self) -> String {
        format!("{} {}", self.emoji, self.name)
    }

    fn may_be_tracked_at(&self, level: i32) -> bool {
        !self.is_boss && self.level <= level
    }

    fn rests_until(&self, last: NaiveDateTime) -> Option<NaiveDateTime> {
        let hours = self.boss_respawn_hours.filter(|hours| *hours > 0)?;
        let back = last + TimeDelta::hours(i64::from(hours));
        (back > now()).then_some(back)
    }
}

/// A creature that fights.
#[derive(Clone, Copy, Debug)]
pub struct Foe(Statistics);

impl Foe {
    pub fn of(creature: &Monster) -> Self {
        Self(of_monster(
            creature.attack,
            creature.defense,
            creature.speed,
            creature.health,
        ))
    }
}

impl Fights for Foe {
    fn statistics(&self) -> Statistics {
        self.0
    }
}

/// A player against a creature, without anybody pressing a button: a boss, a floor of a
/// dungeon (`simulateDuel`).
pub struct AutomaticFight<'a> {
    pub fighter: &'a Fighter,
    pub foe: Foe,
    /// What the player starts with, not always all of their health.
    pub health: f64,
}

impl Duel for AutomaticFight<'_> {
    const RESTS_EVERY_TURN: bool = false;

    fn first(&self) -> &dyn Fights {
        self.fighter
    }

    fn second(&self) -> &dyn Fights {
        &self.foe
    }

    fn healths(&self) -> (f64, f64) {
        (self.health, self.foe.0.max_health)
    }
}
