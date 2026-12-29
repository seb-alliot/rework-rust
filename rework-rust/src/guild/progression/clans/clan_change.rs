//! What a member brought to their clan this season follows them to another one.
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{ExprTrait, OnConflict};

use base_database::db::now;
use entities_community_life::clan_member_contribution::{ActiveModel, Column, Entity};

/// Moves the points of the `season` from a clan to another, for each account of
/// a member. The line is held first: points gained meanwhile are moved too, or
/// go straight to the new clan.
pub async fn move_points(
    db: &ADb,
    data_id: &str,
    user_ids: &[&str],
    from: &str,
    to: &str,
    season: i32,
) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let lines = search!(Entity =>
        GuildId eq data_id, ClanId eq from, UserId in (user_ids), Season eq season, asc UserId)
    .into_select()
    .lock_exclusive()
    .all(&transaction)
    .await?;
    for line in lines {
        Entity::delete_by_id(line.id.as_str())
            .exec(&transaction)
            .await?;
        let moved = ActiveModel {
            id: Set(line.id),
            guild_id: Set(line.guild_id),
            clan_id: Set(to.to_string()),
            user_id: Set(line.user_id),
            season: Set(line.season),
            xp: Set(line.xp),
            created_at: Set(line.created_at),
            updated_at: Set(now()),
        };
        Entity::insert(moved)
            .on_conflict(
                OnConflict::columns([
                    Column::GuildId,
                    Column::ClanId,
                    Column::UserId,
                    Column::Season,
                ])
                .value(Column::Xp, Expr::col((Entity, Column::Xp)).add(line.xp))
                .update_column(Column::UpdatedAt)
                .to_owned(),
            )
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await
}
