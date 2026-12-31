//! Coming into a dungeon: what it asks, and the energy it takes.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;
use sea_query::ExprTrait;

use super::{
    Barred, Halted, WEAKNESS,
    floors::{Bosses, Playable},
    runs::{ACTIVE, Closing, Delving},
    settlement::Outcome,
};
use base_database::db::now;
use entities_games::{
    rpg_dungeon::{Entity as Dungeons, Model as Dungeon},
    rpg_dungeon_run::{ActiveModel, Column, Entity},
    rpg_profile::{Column as Player, Entity as Players},
};
use guild_progression::players::{Character, Playing};

pub(super) trait Reopens {
    /// When a player who came in at `last` may come back; `None` once they may.
    fn opens_again_at(&self, last: Option<NaiveDateTime>) -> Option<NaiveDateTime>;
}

impl Reopens for Dungeon {
    fn opens_again_at(&self, last: Option<NaiveDateTime>) -> Option<NaiveDateTime> {
        let wait = TimeDelta::hours(i64::from(Ord::max(0, self.cooldown_hours)));
        let opens = last? + wait;
        (opens > now()).then_some(opens)
    }
}

/// Starts a game. Its floors are copied on it: changing the dungeon leaves it as it is.
pub async fn enter(player: &impl Playing, dungeon_id: &str) -> Result<(), Halted> {
    let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
    let dungeon = Dungeons::find_by_id(dungeon_id).one(db).await?;
    let dungeon = dungeon
        .filter(|dungeon| dungeon.guild_id == data_id)
        .ok_or(Barred::Gone)?;
    if !dungeon.enabled {
        return Err(Barred::Disabled.into());
    }
    let bosses = Bosses::of(player).await?;
    let names = dungeon.boss_names.as_deref().unwrap_or_default();
    if !bosses.floors(names).are_playable() {
        return Err(Barred::Broken.into());
    }

    let character = player.player().await?;
    if character.level < dungeon.level_required {
        return Err(Barred::Level(dungeon.level_required).into());
    }
    let last: Option<NaiveDateTime> = search!(Entity =>
        DungeonId eq dungeon_id, UserId eq user_id, desc StartedAt)
    .into_select()
    .select_only()
    .column(Column::StartedAt)
    .into_tuple()
    .one(db)
    .await?;
    if let Some(opens) = dungeon.opens_again_at(last) {
        return Err(Barred::Resting(opens).into());
    }
    let cost = dungeon.energy_cost;
    let tired = Barred::Tired {
        energy: character.energy,
        cost,
    };
    if character.energy < cost {
        return Err(tired.into());
    }
    if character.health <= WEAKNESS {
        return Err(Barred::Weak.into());
    }

    // The character is held: of two entries at once, the second finds the game of the first
    // and stops there, its energy untouched.
    let transaction = db.begin().await?;
    character.hold(&transaction).await?;
    let open = search!(Entity => GuildId eq data_id, UserId eq user_id, Status eq ACTIVE)
        .into_select()
        .select_only()
        .columns([Column::Id, Column::LastActionAt])
        .into_tuple::<(String, NaiveDateTime)>()
        .one(&transaction)
        .await?;
    if let Some((run_id, last_action_at)) = open {
        if !player.is_idle(last_action_at) {
            return Err(Barred::Inside.into());
        }
        transaction.close_run(&run_id, Outcome::Defeated).await?;
    }
    let spent = Players::update_many()
        .col_expr(Player::Energy, Expr::col(Player::Energy).sub(cost))
        .col_expr(Player::UpdatedAt, Expr::value(now()))
        .filter(Player::Id.eq(character.id.as_str()))
        .filter(Player::Energy.gte(cost))
        .exec(&transaction)
        .await?;
    if spent.rows_affected == 0 {
        return Err(tired.into());
    }
    let run = ActiveModel {
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        dungeon_id: Set(dungeon.id),
        boss_names: Set(dungeon.boss_names),
        ..Default::default()
    };
    run.insert(&transaction).await?;
    transaction.commit().await?;
    Ok(())
}
