//! What a graph reads of a member.
use runique::prelude::*;

use crate::effects::Around;
use base_database::data_server::data_server_of;
use base_discord::{
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Member, Server},
};
use base_writing::format::created_at_of_id;
use entities_progression::member_level;
use guild_members::member_file::member_profile::{Servers, risk_level};
use guild_workflows::values::MemberValue;

pub async fn member(around: &Around<'_>, id: &str) -> Option<MemberValue> {
    let member = server::member(around.here, id).await.ok()?;
    (*member)
        .as_ref()
        .map(|member| member_value(around.server, member))
}

/// The member as they go through a wire.
// Bot: workflow/effects.ts, `toMemberValue`.
pub fn member_value(server: &Server, member: &Member) -> MemberValue {
    let user = &member.user;
    let worn = user.server_tag();
    // discord.js counts the role everybody has among theirs.
    let mut role_ids: Vec<String> = member.role_ids().map(str::to_string).collect();
    let role_count = role_ids.len();
    role_ids.push(server.id().to_string());
    let joined_at = member.joined_at.as_deref();
    let joined_at = joined_at.and_then(|date| DateTime::parse_from_rfc3339(date).ok());
    MemberValue {
        id: user.id.clone(),
        tag: user.tag(),
        display_name: member.shown_name().to_string(),
        is_bot: user.bot,
        role_ids,
        account_created_at: created_at_of_id(&user.id)
            .map(|date| date.and_utc().timestamp_millis()),
        joined_at: joined_at.map(|date| date.timestamp_millis()),
        has_avatar: Some(user.avatar.is_some()),
        server_tag: Some(worn.map_or_else(String::new, |(_, tag, _)| tag.to_string())),
        has_server_tag: Some(worn.is_some_and(|(guild_id, ..)| guild_id == server.id())),
        is_booster: Some(member.premium_since.is_some()),
        is_admin: Some(server.grants(member, ADMINISTRATOR)),
        role_count: i64::try_from(role_count).ok(),
    }
}

/// From 0 to 100, 0 when it isn't known.
pub async fn risk(around: &Around<'_>, user_id: &str) -> i64 {
    let servers = Servers {
        own: around.here,
        data: around.data_id,
    };
    let risk = risk_level(&around.engine.db, servers, user_id).await;
    risk.map_or(0, i64::from)
}

/// 0 when it isn't known.
pub async fn level(around: &Around<'_>, user_id: &str) -> i64 {
    let db = &around.engine.db;
    let data_id = data_server_of(db, around.here, member_level::Entity).await;
    let level = search!(member_level::Entity =>
        GuildId eq data_id.as_str(), UserId eq user_id)
    .into_select()
    .select_only()
    .column(member_level::Column::Level)
    .into_tuple::<i32>()
    .one(db)
    .await;
    level.ok().flatten().map_or(0, i64::from)
}
