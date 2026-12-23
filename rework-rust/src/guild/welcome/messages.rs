//! `GET /announcement`: the messages of arrival, departure and boost.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use crate::{
    common::{db::read_column, response::Failure},
    entities::{guild, welcome_config as settings},
    guild::{access::InGuild, language},
};

/// `GET /announcement`. A server that never opened the page gets its line
/// here, everything off, with the usual messages in its own language.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    if let Some(saved) = settings::Entity::find_by_id(guild_id).one(db).await? {
        return Ok(Json(json!({ "config": shown_settings(&saved) })).into_response());
    }

    let chosen: Option<Option<String>> =
        read_column::<guild::Entity, _>(db, guild::Column::Language, (guild::Column::Id, guild_id))
            .await?;
    let lang = language::spoken(guild_id, chosen.flatten().as_deref()).await;
    // Two requests may write the line at once: the second one changes nothing.
    settings::Entity::insert_many([settings::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        welcome_enabled: Set(false),
        welcome_message: Set(lang.get("bot.x6_welcome_default_welcome").into_owned()),
        welcome_image_enabled: Set(false),
        leave_enabled: Set(false),
        leave_message: Set(lang.get("bot.x6_welcome_default_leave").into_owned()),
        boost_enabled: Set(false),
        boost_message: Set(lang.get("bot.x6_welcome_default_boost").into_owned()),
        boost_image_enabled: Set(false),
        tag_auto_role_enabled: Set(false),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    let saved = settings::Entity::find_by_id(guild_id)
        .one(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("welcome_configs {guild_id}")))?;
    Ok(Json(json!({ "config": shown_settings(&saved) })).into_response())
}

fn shown_settings(settings: &settings::Model) -> Value {
    json!({
        "guildId": settings.guild_id,
        "welcomeEnabled": settings.welcome_enabled,
        "welcomeChannelId": settings.welcome_channel_id,
        "welcomeMessage": settings.welcome_message,
        "welcomeImageEnabled": settings.welcome_image_enabled,
        "welcomeImageUrl": settings.welcome_image_url,
        "leaveEnabled": settings.leave_enabled,
        "leaveChannelId": settings.leave_channel_id,
        "leaveMessage": settings.leave_message,
        "boostEnabled": settings.boost_enabled,
        "boostChannelId": settings.boost_channel_id,
        "boostMessage": settings.boost_message,
        "boostImageEnabled": settings.boost_image_enabled,
        "boostImageUrl": settings.boost_image_url,
        "joinRoleId": settings.join_role_id,
        "tagAutoRoleEnabled": settings.tag_auto_role_enabled,
        "tagAutoRoleId": settings.tag_auto_role_id,
        "statusScanEnabled": settings.status_scan_enabled,
        "statusScanKeyword": settings.status_scan_keyword,
        "statusScanRoleId": settings.status_scan_role_id,
        "statusScanScope": settings.status_scan_scope,
    })
}
