//! The stays in voice of everybody (`dc/voiceTracking.ts`): two accounts that take turns
//! there may belong to the same person.
use runique::{chrono::TimeDelta, prelude::*};

use super::Passage;
use base_database::db::now;
use base_security::crypto::random_bytes;
use entities_protection::dc_voice_session::{ActiveModel, Column, Entity};
use guild_core::network::data_server_of;

const KEPT: TimeDelta = TimeDelta::days(60);
/// Out of 256 arrivals, how many clear the old stays away: about one in fifty.
const CLEARING: u8 = 5;

pub(super) async fn follow(db: &ADb, passage: &Passage<'_>) -> Result<(), DbErr> {
    let data_id = data_server_of(db, passage.guild_id, Entity).await;
    let data_id = data_id.as_str();
    if let Some(channel_id) = passage.left {
        end(db, passage, data_id, channel_id).await?;
    }
    if let Some(channel_id) = passage.entered {
        add(db, passage, data_id, channel_id, passage.at, None).await?;
        if random_bytes::<1>().is_some_and(|[drawn]| drawn < CLEARING) {
            clear_old(db, data_id).await?;
        }
    }
    Ok(())
}

async fn end(
    db: &ADb,
    passage: &Passage<'_>,
    data_id: &str,
    channel_id: &str,
) -> Result<(), DbErr> {
    let member_id = passage.member_id;
    let open = search!(Entity =>
        GuildId eq data_id, UserId eq member_id, ChannelId eq channel_id, LeftAt isnull)
    .into_select()
    .select_only()
    .column(Column::Id)
    .order_by_desc(Column::JoinedAt)
    .into_tuple::<String>()
    .one(db)
    .await?;
    let Some(id) = open else {
        // Whose arrival wasn't written.
        let joined_at = passage.there_since.unwrap_or(passage.at);
        return add(
            db,
            passage,
            data_id,
            channel_id,
            joined_at,
            Some(passage.at),
        )
        .await;
    };
    Entity::update_many()
        .col_expr(Column::LeftAt, Expr::value(passage.at))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

async fn add(
    db: &ADb,
    passage: &Passage<'_>,
    data_id: &str,
    channel_id: &str,
    joined_at: NaiveDateTime,
    left_at: Option<NaiveDateTime>,
) -> Result<(), DbErr> {
    let line = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(passage.member_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        joined_at: Set(joined_at),
        left_at: Set(left_at),
        created_at: Set(now()),
    };
    line.insert(db).await?;
    Ok(())
}

async fn clear_old(db: &ADb, data_id: &str) -> Result<(), DbErr> {
    Entity::delete_many()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::JoinedAt.lt(now() - KEPT))
        .exec(db)
        .await?;
    Ok(())
}
