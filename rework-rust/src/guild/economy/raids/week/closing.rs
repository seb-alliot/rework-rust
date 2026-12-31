//! The end of a raid, at its hour or before (`resolveRaid`).
use runique::prelude::*;

use super::{OfServer, RESOLVED};
use crate::raids::{assaults::Rewarding, raid_start::OPEN};
use base_database::db::now;
use entities_games::{
    rpg_raid::{Column, Entity, Model as Raid},
    rpg_raid_team as team,
};

pub trait Settling: Rewarding {
    /// Pays the teams that aren't yet, one after the other: one that fails doesn't hold back
    /// the others.
    fn pay_teams(&self, engine: &AEngine) -> impl Future<Output = Result<(), DbErr>> + Send;

    /// Pays every team, the boss beaten or not, and closes the raid. `false` when it was
    /// already closed.
    fn settle(&self, engine: &AEngine) -> impl Future<Output = Result<bool, DbErr>> + Send;
}

impl Settling for Raid {
    async fn pay_teams(&self, engine: &AEngine) -> Result<(), DbErr> {
        let unpaid: Vec<String> =
            search!(team::Entity => RaidId eq self.id.as_str(), RewardedAt isnull)
                .into_select()
                .select_only()
                .column(team::Column::Id)
                .into_tuple()
                .all(&engine.db)
                .await?;
        for team_id in &unpaid {
            if let Err(error) = self.reward(engine, team_id).await {
                tracing::error!(%error, guild_id = %self.guild_id, team_id, "équipe de raid non payée");
            }
        }
        Ok(())
    }

    async fn settle(&self, engine: &AEngine) -> Result<bool, DbErr> {
        self.pay_teams(engine).await?;
        let closed = Entity::update_many()
            .col_expr(Column::Status, Expr::value(RESOLVED))
            .col_expr(Column::ResolvedAt, Expr::value(now()))
            .filter(Column::Id.eq(self.id.as_str()))
            .filter(Column::Status.eq(OPEN))
            .exec(&engine.db)
            .await?;
        // Bot: a team that struck first between its list and the end was never paid. An
        // assault holds the raid open until it is written: none can come after this.
        if let Err(error) = self.pay_teams(engine).await {
            tracing::error!(%error, guild_id = %self.guild_id, "dernières équipes du raid non relues");
        }
        Ok(closed.rows_affected > 0)
    }
}

/// The raids whose hour is past, on the servers `is_ours`.
// Bot: only the servers still fighting raids were looked at: turned off meanwhile, a raid
// stayed open, its teams unpaid.
pub async fn over(db: &ADb, is_ours: fn(&str) -> bool) -> Result<Vec<Raid>, DbErr> {
    let over = search!(Entity => Status eq OPEN, ClosesAt lte now())
        .all(db)
        .await?;
    Ok(Raid::followed(over, db, is_ours).await)
}

/// Its announcement was removed, and the button with it: the next minute posts another one.
pub async fn announce_again(db: &ADb, raid: &Raid) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::AnnouncedAt, Expr::value(None::<NaiveDateTime>))
        .col_expr(Column::AnnounceMessageId, Expr::value(None::<String>))
        .filter(Column::Id.eq(raid.id.as_str()))
        .filter(Column::Status.eq(OPEN))
        .exec(db)
        .await?;
    Ok(())
}
