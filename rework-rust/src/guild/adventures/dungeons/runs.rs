//! The games of the players. They live in the database, to outlast a restart of the bot.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};

use super::{
    Barred, Halted,
    floors::{Bosses, Floor},
    settlement::{Outcome, Settlement, Settling},
};
use base_database::db::now;
use entities_games::{
    rpg_dungeon::{self as dungeon, Model as Dungeon},
    rpg_dungeon_run::{Column, Entity, Model as Row},
};
use guild_progression::{
    game_rules::DUNGEON_PATIENCE,
    players::{Character, Playing},
    purses::Purse,
};

pub(super) const ACTIVE: &str = "ACTIVE";

/// A game under way.
pub struct Run {
    pub row: Row,
    pub dungeon: Dungeon,
    /// Left idle for too long: it isn't played any more.
    pub is_expired: bool,
    bosses: Bosses,
}

impl Run {
    /// Its floors, as they were when the player came in.
    pub fn floors(&self) -> Vec<Floor<'_>> {
        self.bosses.floors(self.row.floor_names())
    }
}

pub(super) trait Climbed {
    /// The bosses of its floors, as they were when the player came in.
    fn floor_names(&self) -> &[String];
}

impl Climbed for Row {
    fn floor_names(&self) -> &[String] {
        self.boss_names.as_deref().unwrap_or_default()
    }
}

pub(super) trait Delving: Playing {
    /// Whether nothing was played since longer than the server allows.
    fn is_idle(&self, last_action_at: NaiveDateTime) -> bool {
        let patience = i64::from(self.rule(DUNGEON_PATIENCE));
        now() - last_action_at > TimeDelta::minutes(patience)
    }

    /// A game and its dungeon, `None` when it isn't one of this player.
    fn own_run(
        &self,
        db: &impl ConnectionTrait,
        run_id: &str,
    ) -> impl Future<Output = Result<Option<(Row, Dungeon)>, DbErr>> + Send {
        async move {
            let found = Entity::find_by_id(run_id)
                .find_also_related(dungeon::Entity)
                .one(db)
                .await?;
            let (data_id, user_id) = (self.data_id(), self.user_id());
            Ok(found
                .filter(|(row, _)| row.guild_id == data_id && row.user_id == user_id)
                .and_then(|(row, dungeon)| Some((row, dungeon?))))
        }
    }
}

impl<P: Playing> Delving for P {}

pub(super) trait Closing: ConnectionTrait + Sized {
    /// Ends a game under way; `false` when it was over already. One left idle for too long is
    /// a defeat: nothing is paid.
    fn close_run(
        &self,
        run_id: &str,
        outcome: Outcome,
    ) -> impl Future<Output = Result<bool, DbErr>> + Send {
        async move {
            let ended = Entity::update_many()
                .col_expr(Column::Status, Expr::value(outcome.written()))
                .col_expr(Column::EndedAt, Expr::value(now()))
                .filter(Column::Id.eq(run_id))
                .filter(Column::Status.eq(ACTIVE))
                .exec(self)
                .await?;
            Ok(ended.rows_affected > 0)
        }
    }
}

impl<C: ConnectionTrait> Closing for C {}

/// The latest game under way of a player, its identifier alone.
pub async fn open_id(player: &impl Playing) -> Result<Option<String>, DbErr> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    search!(Entity =>
        GuildId eq data_id, UserId eq user_id, Status eq ACTIVE, desc StartedAt)
    .into_select()
    .select_only()
    .column(Column::Id)
    .into_tuple()
    .one(player.db())
    .await
}

/// The same, with all it takes to show it.
pub async fn under_way(player: &impl Playing) -> Result<Option<Run>, DbErr> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    let found = search!(Entity =>
        GuildId eq data_id, UserId eq user_id, Status eq ACTIVE, desc StartedAt)
    .into_select()
    .find_also_related(dungeon::Entity)
    .one(player.db())
    .await?;
    let Some((row, Some(dungeon))) = found else {
        return Ok(None);
    };
    Ok(Some(Run {
        is_expired: player.is_idle(row.last_action_at),
        bosses: Bosses::of(player).await?,
        row,
        dungeon,
    }))
}

/// Goes out with the loot. It is also what becomes of a game whose player went elsewhere: it
/// can't be taken up again.
pub async fn leave(player: &impl Playing, run_id: &str) -> Result<Settlement, Halted> {
    let character = player.player().await?;
    let transaction = player.db().begin().await?;
    character.hold(&transaction).await?;
    let (row, dungeon) = player
        .own_run(&transaction, run_id)
        .await?
        .ok_or(Barred::Gone)?;
    if row.status == ACTIVE && player.is_idle(row.last_action_at) {
        return Err(lost(player, transaction, run_id).await);
    }
    if !transaction.close_run(run_id, Outcome::Left).await? {
        return Err(Barred::Stale.into());
    }
    let paid = player.pay(&transaction, &character, &row, None).await?;
    transaction.commit().await?;
    player.count_coins(paid.coins).await;

    let level = player.reached_level(&character, paid.xp).await;
    let total_floors = row.floor_names().len();
    Ok(Settlement {
        level,
        ..Settlement::of(
            Outcome::Left,
            dungeon,
            (row.floors_cleared, total_floors),
            paid,
        )
    })
}

/// Writes that the game is lost, and refuses.
async fn lost(player: &impl Playing, transaction: DatabaseTransaction, run_id: &str) -> Halted {
    let written = async {
        transaction.close_run(run_id, Outcome::Defeated).await?;
        transaction.commit().await
    };
    match written.await {
        Ok(()) => Barred::Expired(player.rule(DUNGEON_PATIENCE)).into(),
        Err(error) => error.into(),
    }
}
