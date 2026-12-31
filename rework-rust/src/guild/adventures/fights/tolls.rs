//! What starting a fight costs: energy, and a wait before the next one
//! (`rpgCombatCooldownPolicy.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::ExprTrait;

use base_database::db::now;
use entities_games::{
    economy_config::Model as Settings,
    rpg_profile::{Column, Entity, Model as Player},
};

const FIGHT_ENERGY: i32 = 15;
const BOSS_ENERGY: i32 = 30;
/// With this health or less, nobody starts a fight.
const FIGHT_WEAKNESS: i32 = 5;
const BOSS_WEAKNESS: i32 = 10;

const HOUR: i64 = 3_600;
const MINUTE: i64 = 60;

/// Creatures and bosses have each their own wait.
#[derive(Clone, Debug)]
pub struct Toll {
    pub energy: i32,
    weakness: i32,
    /// When they last fought that kind of creature.
    last: Column,
    wait: TimeDelta,
    /// What tracking a creature adds to the wait: the last fight is then written ahead.
    more: TimeDelta,
}

impl Toll {
    /// A creature met by chance.
    pub fn of_fight(settings: &Settings) -> Self {
        let seconds = Ord::clamp(settings.fight_cooldown_sec, 0, 3_600);
        Self {
            energy: FIGHT_ENERGY,
            weakness: FIGHT_WEAKNESS,
            last: Column::LastBattle,
            wait: TimeDelta::seconds(i64::from(seconds)),
            more: TimeDelta::zero(),
        }
    }

    /// The creature they track: dearer, and the next fight comes later.
    pub fn of_hunt(settings: &Settings) -> Self {
        let fight = Self::of_fight(settings);
        let energy = Ord::clamp(settings.hunt_energy_percent, 100, 500);
        let wait = Ord::clamp(settings.hunt_cooldown_percent, 100, 1_000);
        // A hundredth of a second is ten milliseconds.
        let more = fight.wait.num_seconds() * 10 * i64::from(wait - 100);
        Self {
            energy: (fight.energy * energy + 99) / 100,
            more: TimeDelta::milliseconds(more),
            ..fight
        }
    }

    pub fn of_boss(settings: &Settings) -> Self {
        let minutes = Ord::clamp(settings.boss_cooldown_min, 0, 1_440);
        Self {
            energy: BOSS_ENERGY,
            weakness: BOSS_WEAKNESS,
            last: Column::LastBossBattle,
            wait: TimeDelta::minutes(i64::from(minutes)),
            more: TimeDelta::zero(),
        }
    }

    /// The whole wait between this fight and the next one.
    pub fn whole_wait(&self) -> TimeDelta {
        self.wait + self.more
    }

    /// How long they still have to wait.
    pub fn left_for(&self, player: &Player) -> Option<TimeDelta> {
        let left = self.last_of(player)? + self.wait - now();
        (self.wait > TimeDelta::zero() && left > TimeDelta::zero()).then_some(left)
    }

    pub const fn is_too_weak(&self, player: &Player) -> bool {
        player.health <= self.weakness
    }

    /// Takes the energy and starts the wait, both at once; `false`, and nothing taken, when
    /// another fight did meanwhile.
    pub async fn pay(&self, db: &ADb, player: &Player) -> Result<bool, DbErr> {
        let at = now();
        let paid = Entity::update_many()
            .col_expr(Column::Energy, Expr::col(Column::Energy).sub(self.energy))
            .col_expr(self.last, Expr::value(at + self.more))
            .col_expr(Column::UpdatedAt, Expr::value(at))
            .filter(Column::Id.eq(player.id.as_str()))
            .filter(Column::Energy.gte(self.energy))
            .filter(
                Condition::any()
                    .add(self.last.is_null())
                    .add(self.last.lte(at - self.wait)),
            )
            .exec(db)
            .await?;
        Ok(paid.rows_affected > 0)
    }

    /// Gives back what [`Toll::pay`] took, for a fight that couldn't happen. `player` as they
    /// were before it.
    pub async fn give_back(&self, db: &ADb, player: &Player) -> Result<(), DbErr> {
        Entity::update_many()
            .col_expr(Column::Energy, Expr::col(Column::Energy).add(self.energy))
            .col_expr(self.last, Expr::value(self.last_of(player)))
            .col_expr(Column::UpdatedAt, Expr::value(now()))
            .filter(Column::Id.eq(player.id.as_str()))
            .exec(db)
            .await?;
        Ok(())
    }

    /// The column that holds the wait, and what starts it again now that the fight is over.
    pub(super) fn again(&self) -> (Column, NaiveDateTime) {
        (self.last, now() + self.more)
    }

    const fn last_of(&self, player: &Player) -> Option<NaiveDateTime> {
        match self.last {
            Column::LastBossBattle => player.last_boss_battle,
            _ => player.last_battle,
        }
    }
}

pub trait Waited {
    /// A wait as both languages read it: `1h 05min`, `12min 30s`, `45s`.
    fn written(&self) -> String;
}

impl Waited for TimeDelta {
    fn written(&self) -> String {
        let whole = Ord::max(1, (self.num_milliseconds() + 999).div_euclid(1_000));
        let (hours, minutes, seconds) = (whole / HOUR, whole % HOUR / MINUTE, whole % MINUTE);
        match (hours, minutes, seconds) {
            (0, 0, _) => format!("{seconds}s"),
            (0, _, 0) => format!("{minutes}min"),
            (0, ..) => format!("{minutes}min {seconds:02}s"),
            _ => format!("{hours}h {minutes:02}min"),
        }
    }
}
