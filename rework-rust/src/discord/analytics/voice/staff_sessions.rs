//! The stays in voice of the members of the staff, which their planning shows.
use runique::prelude::*;

use super::Passage;
use base_discord::server_content::server;
use entities_team::{
    staff_member as staff,
    staff_voice_session::{ActiveModel, Column, Entity},
};
use guild_core::network::data_server_of;

/// Whose stay it is.
struct Member<'a> {
    /// The server that has the staff, the main one in a network.
    data_id: &'a str,
    staff_id: &'a str,
}

pub(super) async fn follow(db: &ADb, passage: &Passage<'_>) -> Result<(), DbErr> {
    let data_id = data_server_of(db, passage.guild_id, Entity).await;
    let (data_id, user_id) = (data_id.as_str(), passage.member_id);
    let staff_id = search!(staff::Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column(staff::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
    let Some(staff_id) = &staff_id else {
        return Ok(());
    };
    let member = Member { data_id, staff_id };
    if let Some(channel_id) = passage.left {
        end(db, passage, &member, channel_id).await?;
    }
    if let Some(channel_id) = passage.entered {
        let joined_at = passage.at;
        add(db, passage, &member, channel_id, joined_at, None).await?;
    }
    Ok(())
}

async fn end(
    db: &ADb,
    passage: &Passage<'_>,
    member: &Member<'_>,
    channel_id: &str,
) -> Result<(), DbErr> {
    let (data_id, staff_id) = (member.data_id, member.staff_id);
    let open = search!(Entity =>
        GuildId eq data_id, StaffUserId eq staff_id, ChannelId eq channel_id, LeftAt isnull)
    .into_select()
    .select_only()
    .columns([Column::Id, Column::JoinedAt])
    .order_by_desc(Column::JoinedAt)
    .into_tuple::<(String, NaiveDateTime)>()
    .one(db)
    .await?;
    let Some((id, joined_at)) = open else {
        let joined_at = passage.there_since.unwrap_or(passage.at);
        return add(db, passage, member, channel_id, joined_at, Some(passage.at)).await;
    };
    // The bot restarted since: only the line says when they entered.
    let since = passage.there_since.unwrap_or(joined_at);
    Entity::update_many()
        .set(ActiveModel {
            left_at: Set(Some(passage.at)),
            duration_seconds: Set(Some(seconds_between(since, passage.at))),
            ..Default::default()
        })
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

async fn add(
    db: &ADb,
    passage: &Passage<'_>,
    member: &Member<'_>,
    channel_id: &str,
    joined_at: NaiveDateTime,
    left_at: Option<NaiveDateTime>,
) -> Result<(), DbErr> {
    let line = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(member.data_id.to_string()),
        staff_user_id: Set(member.staff_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        channel_name: Set(name_of(passage.guild_id, channel_id).await),
        joined_at: Set(joined_at),
        left_at: Set(left_at),
        duration_seconds: Set(left_at.map(|left_at| seconds_between(joined_at, left_at))),
    };
    line.insert(db).await?;
    Ok(())
}

fn seconds_between(since: NaiveDateTime, until: NaiveDateTime) -> i32 {
    i32::try_from((until - since).num_seconds()).unwrap_or(i32::MAX)
}

/// The stay is written without the name when nobody can tell it.
async fn name_of(guild_id: &str, channel_id: &str) -> Option<String> {
    let server = server::server(guild_id).await.ok()?;
    let channel = (*server).as_ref()?.channel(channel_id)?;
    Some(channel.name.clone())
}
