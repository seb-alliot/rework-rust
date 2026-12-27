//! `GET /api/dashboard/guilds/{guild_id}/nickname-moderation`: when the bot
//! checks nicknames, against what, and whom it lets through.
//!
//! These are settings of the server itself, even inside a network. Saving
//! them stays with the bot: it mirrors the banned words in Discord's AutoMod.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use base_web::response::Failure;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};

/// The module, and its section.
const NICKNAME_MODERATION: &str = "nickname_moderation";

/// The columns of the server the page shows.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Settings {
    auto_nickname_moderation_enabled: bool,
    nickname_moderation_whitelist: Option<Vec<String>>,
    nickname_moderation_bypass: Option<Vec<String>>,
    nick_mod_on_join: bool,
    nick_mod_on_update: bool,
    nick_mod_check_invisible: bool,
    nick_mod_check_global: bool,
    nick_mod_check_custom: bool,
    nick_mod_discord_auto_mod_sync: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownSettings {
    enabled: bool,
    whitelist: Vec<String>,
    bypass: Vec<String>,
    on_join: bool,
    on_update: bool,
    check_invisible: bool,
    check_global: bool,
    check_custom: bool,
    discord_auto_mod_sync: bool,
}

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
    let server = guild::Entity::find_by_id(member.guild_id.as_str())
        .into_partial_model::<Settings>()
        .one(db)
        .await?;
    let Some(server) = server else {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let settings = ShownSettings {
        enabled: server.auto_nickname_moderation_enabled,
        whitelist: server.nickname_moderation_whitelist.unwrap_or_default(),
        bypass: server.nickname_moderation_bypass.unwrap_or_default(),
        on_join: server.nick_mod_on_join,
        on_update: server.nick_mod_on_update,
        check_invisible: server.nick_mod_check_invisible,
        check_global: server.nick_mod_check_global,
        check_custom: server.nick_mod_check_custom,
        discord_auto_mod_sync: server.nick_mod_discord_auto_mod_sync,
    };
    Ok(Json(settings).into_response())
}
