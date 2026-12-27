//! `/api/dashboard/guilds/{guild_id}/patch-notes`: the channel where the server
//! receives Kotbo's announcements. It follows the bot's own announcement channel.
mod routes;

pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::read_column;
use base_discord::{
    DiscordError,
    rights::permissions::{MANAGE_WEBHOOKS, VIEW_CHANNEL},
    server_content::{
        followed_channels::{follow, unfollow},
        server::{self, kind},
    },
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use entities_kotbo_admin::bot_global_config;
use entities_servers::guild;
use guild_core::{access::InGuild, journal, language, save};

/// The channels the announcements are published in, for the servers speaking
/// French and for the others.
const FRENCH_SOURCE: &str = "BROADCAST_SOURCE_CHANNEL";
const ENGLISH_SOURCE: &str = "BROADCAST_SOURCE_CHANNEL_EN";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    guild_id: String,
    channel_id: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let channel_id = chosen(&engine.db, &member.guild_id).await?;
    Ok(Json(json!({ "channelId": channel_id })).into_response())
}

/// The channel of the server, if it has one.
pub async fn chosen(db: &ADb, guild_id: &str) -> Result<Option<String>, DbErr> {
    let channel_id = read_column::<guild::Entity, Option<String>>(
        db,
        guild::Column::BroadcastChannelId,
        (guild::Column::Id, guild_id),
    );
    Ok(channel_id.await?.flatten())
}

pub async fn save_channel(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let sent = body.get("channelId").and_then(Value::as_str);
    let Some(channel_id) = sent.filter(|id| is_discord_id(id)) else {
        return Err(refused("api.channel_invalid"));
    };
    let moved = move_to(&engine.db, &member.guild_id, channel_id).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let is_old_kept = moved?;
    journal::note(
        &engine.db,
        &member,
        journal::Entry {
            module: "Mises à jour",
            action: "Salon des notes de mise à jour",
            details: &format!("Salon : <#{channel_id}>"),
            kind: "Manuel",
            channel_id: Some(channel_id),
        },
    )
    .await;
    Ok(Json(json!({ "channelId": channel_id, "oldFollowKept": is_old_kept })).into_response())
}

/// Receives the announcements in `channel_id` from now on. Tells whether the
/// channel used until now still receives them, Discord refusing to stop it.
async fn move_to(db: &ADb, guild_id: &str, channel_id: &str) -> Result<bool, Failure> {
    type Row = (Option<String>, Option<String>, Option<String>);
    let known: Option<Row> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::Language,
            guild::Column::BroadcastChannelId,
            guild::Column::BroadcastFollowedSourceId,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((language, old_channel, old_source)) = known else {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let source = source_for(db, guild_id, language.as_deref()).await?;
    if source
        .as_ref()
        .is_some_and(|source| source.guild_id == guild_id)
    {
        return Err(refused("api.updates_source_server"));
    }
    let source_id = source.map(|source| source.channel_id);
    check_channel(guild_id, channel_id, source_id.as_deref()).await?;

    let Some(source_id) = source_id else {
        // Nothing to follow yet: the bot will when a source is chosen.
        let changes = guild::ActiveModel {
            broadcast_channel_id: Set(Some(channel_id.to_string())),
            ..Default::default()
        };
        save(db, guild_id, changes).await?;
        return Ok(false);
    };
    follow(
        channel_id,
        &source_id,
        "Abonnement aux annonces globales Kotbo",
    )
    .await
    .map_err(|error| match error {
        DiscordError::Refused(status) => {
            tracing::warn!(
                status,
                guild_id,
                channel_id,
                "abonnement aux annonces refusé"
            );
            refused("api.updates_follow_refused")
        }
        error => error.into(),
    })?;
    let changes = guild::ActiveModel {
        broadcast_channel_id: Set(Some(channel_id.to_string())),
        broadcast_followed_source_id: Set(Some(source_id.clone())),
        ..Default::default()
    };
    save(db, guild_id, changes).await?;

    // The source followed until now: another one when the server changed its
    // language. Kept, the announcements would come in both.
    let old_source = old_source.filter(|old| *old != source_id);
    if let Some(old_source) = &old_source {
        has_left_sources(channel_id, &[old_source.as_str()]).await;
    }
    let Some(old_channel) = old_channel.filter(|old| !old.is_empty() && old != channel_id) else {
        return Ok(false);
    };
    let mut sources = vec![source_id.as_str()];
    sources.extend(old_source.as_deref());
    Ok(!has_left_sources(&old_channel, &sources).await)
}

/// Whether `channel_id` doesn't follow `sources` anymore.
async fn has_left_sources(channel_id: &str, sources: &[&str]) -> bool {
    let left = unfollow(
        channel_id,
        sources,
        "Salon des notes de mise à jour déplacé",
    )
    .await;
    if let Err(error) = &left {
        tracing::warn!(%error, channel_id, "ancien abonnement aux annonces non retiré");
    }
    left.is_ok()
}

/// The channel the server follows: the English one when there is one and the
/// server doesn't speak French.
async fn source_for(
    db: &ADb,
    guild_id: &str,
    language: Option<&str>,
) -> Result<Option<Source>, DbErr> {
    let keys = [FRENCH_SOURCE, ENGLISH_SOURCE];
    let rows = bot_global_config::Entity::find()
        .filter(bot_global_config::Column::Key.is_in(keys))
        .all(db)
        .await?;
    let source = |key: &str| {
        let row = rows.iter().find(|row| row.key == key)?;
        serde_json::from_str::<Source>(&row.value)
            .ok()
            .filter(|source| !source.guild_id.is_empty() && !source.channel_id.is_empty())
    };
    if let Some(english) = source(ENGLISH_SOURCE) {
        let language = language::spoken(guild_id, language).await;
        if language.code() == "en" {
            return Ok(Some(english));
        }
    }
    Ok(source(FRENCH_SOURCE))
}

/// Refuses a channel that can't follow another one, or where the bot may not
/// set it up.
async fn check_channel(
    guild_id: &str,
    channel_id: &str,
    source_id: Option<&str>,
) -> Result<(), Failure> {
    let bot_id = server::bot_id().await?;
    // A permission given a moment ago counts: the server is asked again.
    let (server, bot) = tokio::try_join!(
        server::ask_server(guild_id),
        server::ask_member(guild_id, &bot_id)
    )?;
    let is_usable = match (server, bot) {
        (Some(server), Some(bot)) => {
            server.channels.iter().any(|channel| {
                channel.id == channel_id && matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT)
            }) && Some(channel_id) != source_id
                && server.allows(channel_id, &bot, VIEW_CHANNEL | MANAGE_WEBHOOKS)
        }
        _ => false,
    };
    if is_usable {
        Ok(())
    } else {
        Err(refused("api.updates_channel_permissions"))
    }
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}
