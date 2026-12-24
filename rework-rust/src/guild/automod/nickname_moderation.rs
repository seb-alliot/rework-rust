//! `GET /api/dashboard/guilds/{guild_id}/nickname-moderation`: when the bot
//! checks nicknames, against what, and whom it lets through.
//!
//! These are settings of the server itself, even inside a network. Saving
//! them stays with the bot: it mirrors the banned words in Discord's AutoMod.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::{
    common::response::Failure,
    entities::guild,
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
    },
};

/// The module, and its section.
const NICKNAME_MODERATION: &str = "nickname_moderation";

/// Refuses a member who may not change these settings. The bot checks it again.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, NICKNAME_MODERATION)
        .await?
        .rights(NICKNAME_MODERATION);
    if member.access.can_manage_settings() || rights.can_configure {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// The nicknames always let through, and the members never checked.
pub async fn exceptions(db: &ADb, guild_id: &str) -> Result<(Vec<String>, Vec<String>), DbErr> {
    type Lists = (Option<Vec<String>>, Option<Vec<String>>);
    let lists: Option<Lists> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::NicknameModerationWhitelist)
        .column(guild::Column::NicknameModerationBypass)
        .into_tuple()
        .one(db)
        .await?;
    let (nicknames, members) = lists.unwrap_or_default();
    Ok((nicknames.unwrap_or_default(), members.unwrap_or_default()))
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, NICKNAME_MODERATION)
        .await?
        .rights(NICKNAME_MODERATION);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(NICKNAME_MODERATION));
    }
    let Some(server) = guild::Entity::find_by_id(member.guild_id.as_str())
        .one(db)
        .await?
    else {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let settings = json!({
        "enabled": server.auto_nickname_moderation_enabled,
        "whitelist": server.nickname_moderation_whitelist.as_deref().unwrap_or_default(),
        "bypass": server.nickname_moderation_bypass.as_deref().unwrap_or_default(),
        "onJoin": server.nick_mod_on_join,
        "onUpdate": server.nick_mod_on_update,
        "checkInvisible": server.nick_mod_check_invisible,
        "checkGlobal": server.nick_mod_check_global,
        "checkCustom": server.nick_mod_check_custom,
        "discordAutoModSync": server.nick_mod_discord_auto_mod_sync,
    });
    Ok(Json(settings).into_response())
}
