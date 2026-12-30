//! The jail of a server: whether it has one, and with
//! `GET /raid-protection/jail/members` the members kept there, the latest
//! first. `POST /raid-protection/jail/provision` sets it up.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::t,
};

use super::{Doing, enter};
use base_database::db::read_column;
use base_discord::{
    rights::{
        permissions::{MANAGE_CHANNELS, MANAGE_ROLES},
        reach::BotReach,
    },
    server_content::server,
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use entities_protection::{member_jail as jail, raid_protection_config as settings};
use guild_core::{
    access::{InGuild, Own},
    journal,
    network::data_server_of,
};
use guild_moderation::applied_sanctions::jail::setup::{self, SetUp};

/// The page shows the latest only.
const MOST_MEMBERS: u64 = 200;

/// Whether the server has a jail: its role is chosen and still exists. Without
/// Discord there is none, as for the bot.
pub async fn is_set_up(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let role_id: Option<Option<String>> = read_column::<settings::Entity, _>(
        db,
        settings::Column::JailRoleId,
        (settings::Column::GuildId, guild_id),
    )
    .await?;
    let Some(role_id) = role_id.flatten().filter(|id| !id.is_empty()) else {
        return Ok(false);
    };
    let server = server::server(guild_id)
        .await
        .inspect_err(|error| tracing::warn!(%error, guild_id, "rôle de la prison non vérifié"));
    Ok(server.is_ok_and(|server| {
        (*server)
            .as_ref()
            .is_some_and(|server| server.roles.iter().any(|role| role.id == role_id))
    }))
}

/// `{ createChannel }`
pub async fn send_set_up(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let with_channel = sent.get("createChannel").and_then(Value::as_bool);
    let made = set_up(&engine, &member, with_channel == Some(true)).await?;
    Ok(Json(made).into_response())
}

/// Makes the role of the jail, and its channel when it is asked for, or puts them right.
pub async fn set_up(
    engine: &AEngine,
    member: &InGuild,
    with_channel: bool,
) -> Result<SetUp, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    let reach = BotReach::on(guild_id).await?;
    if !(reach.has(MANAGE_ROLES) && reach.has(MANAGE_CHANNELS)) {
        let why = t("api.jail_bot_rights_missing");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let made = setup::set_up(db, guild_id, with_channel).await?;
    forget_server_at_once(engine, guild_id).await;
    let details = format!(
        "Rôle {}, {} salon(s) masqué(s)",
        made.role_id, made.channels_updated
    );
    let action = "Rôle Jail provisionné";
    journal::note_by_hand(db, member, "Kotbo Vision", action, &details).await;
    Ok(made)
}

#[derive(Serialize)]
pub struct JailsAnswer<'a> {
    pub jails: Vec<ShownJail<'a>>,
}

pub async fn read_members(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server_of(db, &member.guild_id, jail::Entity).await;
    let jails = search!(jail::Entity => GuildId eq data_id, desc CreatedAt)
        .limit(MOST_MEMBERS)
        .all(db)
        .await?;
    let jails: Vec<_> = jails.iter().map(jail_as_json).collect();
    Ok(Json(JailsAnswer { jails }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownJail<'a> {
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub sanction_id: Option<&'a str>,
    pub source: &'a str,
    pub role_ids: &'a [String],
    pub reason: Option<&'a str>,
    pub release_at: Option<String>,
    pub created_at: String,
}

fn jail_as_json(jail: &jail::Model) -> ShownJail<'_> {
    ShownJail {
        guild_id: &jail.guild_id,
        user_id: &jail.user_id,
        sanction_id: jail.sanction_id.as_deref(),
        source: &jail.source,
        role_ids: jail.role_ids.as_deref().unwrap_or_default(),
        reason: jail.reason.as_deref(),
        release_at: jail.release_at.as_ref().map(iso_date),
        created_at: iso_date(&jail.created_at),
    }
}
