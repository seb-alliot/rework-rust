//! What the server is: its card, what is set up and what its protection holds.
use chrono::DateTime;
use runique::prelude::*;
use sea_orm::{Condition, Select};

use super::{Reading, Section, count};
use base_database::db::read_column;
use base_discord::{
    DiscordError,
    server_content::server::{self, Server},
};
use base_writing::format::IsoDate;
use entities_protection::{member_jail as jail, raid_protection_config, tag_wave, vision_review};
use entities_servers::guild;
use entities_team::staff_role;

/// The rows of `found`, counted.
pub(super) async fn counted<E: EntityTrait>(
    reading: &Reading<'_>,
    found: Select<E>,
) -> Result<i64, DbErr> {
    let counted = found
        .select_only()
        .expr_as(count(), "found")
        .into_tuple::<i64>()
        .one(&reading.engine.db)
        .await?;
    Ok(counted.unwrap_or(0))
}

/// The card of a server.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ServerInfo {
    name: Option<String>,
    member_count: Option<i64>,
    boost_level: Option<u8>,
    boost_count: Option<i64>,
    owner_tag: Option<String>,
    created_at: Option<IsoDate>,
}

/// Every field `null` for a server the bot isn't in.
pub(super) async fn server_info(reading: &Reading<'_>) -> Result<ServerInfo, DiscordError> {
    let server = server::server(reading.guild_id).await?;
    let Some(server) = server.as_ref().as_ref() else {
        return Ok(ServerInfo::default());
    };
    let owner = server::member(reading.guild_id, server.owner_id()).await;
    let owner = owner
        .as_deref()
        .ok()
        .and_then(Option::as_ref)
        .map(|owner| owner.user.username.clone());
    Ok(ServerInfo {
        name: Some(server.name.clone()),
        member_count: server.member_count,
        boost_level: Some(server.premium_tier),
        boost_count: Some(server.boost_count.unwrap_or(0)),
        owner_tag: owner,
        created_at: created_at(server),
    })
}

/// Discord writes in an identifier when it was given.
fn created_at(server: &Server) -> Option<IsoDate> {
    const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;
    let id: u64 = server.id().parse().ok()?;
    let milliseconds = i64::try_from(id >> 22).ok()? + DISCORD_STARTED_MS;
    let date = DateTime::from_timestamp_millis(milliseconds)?;
    Some(IsoDate(date.naive_utc()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct QuickGuide {
    bot_invited: bool,
    logs_configured: bool,
    tickets_configured: bool,
    staff_roles_configured: bool,
}

pub(super) async fn quick_guide(reading: &Reading<'_>) -> Section<QuickGuide> {
    let db = &reading.engine.db;
    let settings = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::LogChannelId,
            guild::Column::TicketChannelId,
            guild::Column::TicketCategoryId,
        ])
        .filter(guild::Column::Id.eq(reading.guild_id))
        .into_tuple::<(Option<String>, Option<String>, Option<String>)>()
        .one(db);
    let staff_roles = counted(
        reading,
        staff_role::Entity::find()
            .filter(staff_role::Column::GuildId.eq(reading.data_id))
            .filter(staff_role::Column::Enabled.eq(true)),
    );
    let (settings, staff_roles, server) =
        tokio::join!(settings, staff_roles, server::server(reading.guild_id));
    let (log_channel, ticket_channel, ticket_category) = settings?.unwrap_or_default();
    let is_set = |id: &Option<String>| id.as_ref().is_some_and(|id| !id.is_empty());
    Ok(QuickGuide {
        // Discord silent, the bot is taken to be there.
        bot_invited: server.as_deref().map_or(true, Option::is_some),
        logs_configured: is_set(&log_channel),
        tickets_configured: is_set(&ticket_channel) || is_set(&ticket_category),
        staff_roles_configured: staff_roles? > 0,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Shield {
    configured: bool,
    jailed: i64,
    jailed_recently: i64,
    open_waves: i64,
    pending_vision: i64,
}

pub(super) async fn shield(reading: &Reading<'_>) -> Section<Shield> {
    let db = &reading.engine.db;
    let configured = read_column::<raid_protection_config::Entity, String>(
        db,
        raid_protection_config::Column::GuildId,
        (raid_protection_config::Column::GuildId, reading.guild_id),
    );
    let lately = Condition::all().add(jail::Column::CreatedAt.gte(reading.since));
    let jailed = jail::Entity::find()
        .select_only()
        .expr_as(count(), "jailed")
        .expr_as(count().filter(lately), "lately")
        .filter(jail::Column::GuildId.eq(reading.data_id))
        .into_tuple::<(i64, i64)>()
        .one(db);
    let waves = counted(
        reading,
        tag_wave::Entity::find()
            .filter(tag_wave::Column::GuildId.eq(reading.data_id))
            .filter(tag_wave::Column::Status.eq("OPEN")),
    );
    let images = counted(
        reading,
        vision_review::Entity::find()
            .filter(vision_review::Column::GuildId.eq(reading.data_id))
            .filter(vision_review::Column::Status.eq("PENDING")),
    );
    let (configured, jailed, waves, images) = tokio::try_join!(configured, jailed, waves, images)?;
    let (jailed, lately) = jailed.unwrap_or_default();
    Ok(Shield {
        configured: configured.is_some(),
        jailed,
        jailed_recently: lately,
        open_waves: waves,
        pending_vision: images,
    })
}
