//! A journey, its events and their choices (`startTravel`, `resolveTravel` and
//! `chooseAdventureOutcome` of `economyService.ts`). It lasts a few real minutes, and what
//! happens on the way is settled when the player comes back to see.
mod choosing;
mod drawing;

use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::UpdateMany;
use sea_query::ExprTrait;

pub use self::choosing::{Luck, Outcome, choose};

use self::drawing::drawn;
use base_database::db::now;
use entities_games::{
    rpg_adventure_event::Model as Event,
    rpg_profile::{Column, Entity, Model as Player},
};
use guild_economy::adventure::adventure_events::{choices, of_server, resolved};
use guild_progression::{
    players::Playing,
    refusals::{Refusal, Stopped},
};

/// What leaving costs.
pub const ENERGY: i32 = 20;
const MINUTE_MS: i64 = 60_000;

pub struct Destination {
    /// As the character keeps it, in French whatever the server speaks: the site and the
    /// TypeScript bot read it too.
    pub name: &'static str,
    pub minutes: i32,
    /// The key of its button.
    pub label: &'static str,
    /// The key of its name.
    pub shown_name: &'static str,
}

pub static DESTINATIONS: [Destination; 3] = [
    Destination {
        name: "Forêt Mystique",
        minutes: 5,
        label: "rpg_travel_dest_forest_label",
        shown_name: "rpg_travel_dest_forest",
    },
    Destination {
        name: "Montagnes du Destin",
        minutes: 15,
        label: "rpg_travel_dest_mountains_label",
        shown_name: "rpg_travel_dest_mountains",
    },
    Destination {
        name: "Marécage Maudit",
        minutes: 30,
        label: "rpg_travel_dest_swamp_label",
        shown_name: "rpg_travel_dest_swamp",
    },
];

/// What a player runs into.
pub struct Encounter {
    pub event_id: String,
    pub title: String,
    pub description: String,
    pub emoji: String,
    /// Each choice, and whether the player has the level for it.
    pub choices: Vec<(String, bool)>,
}

/// Where a player stands in their journey.
pub enum Stage {
    AtHome,
    OnTheWay {
        minutes_left: i64,
    },
    /// Nothing happened: the journey is over.
    Uneventful,
    Met(Encounter),
}

/// A character on a journey.
trait Traveller {
    /// The minutes left before they arrive, `None` once they did.
    fn minutes_left(&self) -> Option<i64>;

    /// What they run into: the same however often they look, or it would be enough to look
    /// again until the best one comes.
    fn event(&self, db: &ADb) -> impl Future<Output = Result<Option<Event>, DbErr>> + Send;

    /// Ends the journey, unless it is over already.
    fn back_home(&self) -> UpdateMany<Entity>;
}

impl Traveller for Player {
    fn minutes_left(&self) -> Option<i64> {
        let whole = TimeDelta::minutes(i64::from(self.travel_duration_min));
        (self.travel_started_at? + whole - now()).minutes_to_wait()
    }

    async fn event(&self, db: &ADb) -> Result<Option<Event>, DbErr> {
        let mut events = of_server(db, &self.guild_id).await?;
        let event_id = drawn(&resolved(&events), self).map(ToString::to_string);
        let at = event_id.and_then(|id| events.iter().position(|event| event.id == id));
        Ok(at.map(|at| events.swap_remove(at)))
    }

    fn back_home(&self) -> UpdateMany<Entity> {
        Entity::update_many()
            .col_expr(Column::IsTraveling, Expr::value(false))
            .col_expr(Column::TravelDestination, Expr::value(None::<String>))
            .col_expr(Column::TravelDurationMin, Expr::value(0))
            .col_expr(Column::TravelStartedAt, Expr::value(None::<NaiveDateTime>))
            .col_expr(Column::LastTravelEndedAt, Expr::value(now()))
            .col_expr(Column::UpdatedAt, Expr::value(now()))
            .filter(Column::Id.eq(self.id.as_str()))
            .filter(Column::IsTraveling.eq(true))
    }
}

trait MinutesToWait {
    /// The minutes begun, `None` when there is nothing left to wait.
    fn minutes_to_wait(&self) -> Option<i64>;
}

impl MinutesToWait for TimeDelta {
    fn minutes_to_wait(&self) -> Option<i64> {
        let left = self.num_milliseconds();
        (left > 0).then_some((left + MINUTE_MS - 1) / MINUTE_MS)
    }
}

trait Roaming: Playing {
    /// Refuses when the server closed the game.
    fn may_roam(&self) -> Result<(), Refusal> {
        if self.settings().rpg_enabled {
            Ok(())
        } else {
            Err(Refusal::of("rpg_err_adventure_disabled", &[]))
        }
    }
}

impl<P: Playing> Roaming for P {}

/// Where `traveller` stands. Seen once they arrived, a journey without any event ends.
pub async fn stage(player: &impl Playing, traveller: &Player) -> Result<Stage, DbErr> {
    if !traveller.is_traveling {
        return Ok(Stage::AtHome);
    }
    if let Some(minutes_left) = traveller.minutes_left() {
        return Ok(Stage::OnTheWay { minutes_left });
    }
    let db = player.db();
    let Some(event) = traveller.event(db).await? else {
        traveller.back_home().exec(db).await?;
        return Ok(Stage::Uneventful);
    };
    Entity::update_many()
        .col_expr(Column::LastEventAt, Expr::value(now()))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(traveller.id.as_str()))
        .exec(db)
        .await?;
    let level = i64::from(traveller.level);
    let choices = choices(&event.choices).into_iter();
    let choices = choices
        .map(|choice| (choice.text.to_string(), choice.min_level <= level))
        .collect();
    Ok(Stage::Met(Encounter {
        event_id: event.id,
        title: event.title,
        description: event.description,
        emoji: event.emoji,
        choices,
    }))
}

/// Sends `traveller` away, for some energy.
pub async fn leave(
    player: &impl Playing,
    traveller: &Player,
    destination: &Destination,
) -> Result<(), Stopped> {
    player.may_roam()?;
    let refused = |text: &'static str| Err(Refusal::of(text, &[]).into());
    if traveller.is_traveling {
        return refused("rpg_err_travel_already");
    }
    if traveller.health <= 0 {
        return refused("rpg_err_travel_no_health");
    }
    if traveller.energy < ENERGY {
        let cost = [("cost", i64::from(ENERGY))];
        return Err(Refusal::counting("rpg_err_travel_energy", &cost).into());
    }
    if let Some(ended) = traveller.last_travel_ended_at {
        let pause = TimeDelta::minutes(i64::from(player.settings().adventure_cooldown_min));
        if let Some(minutes) = (ended + pause - now()).minutes_to_wait() {
            let minutes = [("minutes", minutes)];
            return Err(Refusal::counting("rpg_err_travel_cooldown", &minutes).into());
        }
    }

    // Asked again as it is written: two clicks at once would both leave.
    let left = Entity::update_many()
        .col_expr(Column::IsTraveling, Expr::value(true))
        .col_expr(Column::TravelDestination, Expr::value(destination.name))
        .col_expr(Column::TravelDurationMin, Expr::value(destination.minutes))
        .col_expr(Column::TravelStartedAt, Expr::value(now()))
        .col_expr(Column::Energy, Expr::col(Column::Energy).sub(ENERGY))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(traveller.id.as_str()))
        .filter(Column::Energy.gte(ENERGY))
        .filter(Column::IsTraveling.eq(false))
        .exec(player.db())
        .await?;
    if left.rows_affected == 0 {
        return refused("rpg_err_travel_start_failed");
    }
    Ok(())
}
