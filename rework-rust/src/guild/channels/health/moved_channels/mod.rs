//! `/api/dashboard/guilds/{guild_id}/channel-health/{split,archive,archives}`: a second
//! channel next to one that carries too many messages, and one nobody writes in any
//! more put away under the archives, then taken out of them.
mod archiving;
mod restoring;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::channel_health::{Doing, enter};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{
    DiscordError,
    server_content::{
        channel_changes::{self, ChannelSettings},
        server::{self, Channel, Server, kind},
    },
};
use base_web::{request::JsonBody, response::Failure};
use entities_channels::channel_health_config as settings;
use guild_core::{access::Own, language};

pub use archiving::put_away;
pub use restoring::restore;

fn failed(why: &str) -> Failure {
    Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &t(why))
}

fn channel_in(body: &Value) -> Result<&str, Failure> {
    let channel_id = body["channelId"].as_str().filter(|id| !id.is_empty());
    channel_id.ok_or_else(|| {
        Failure::refused(
            StatusCode::BAD_REQUEST,
            &t("api.channel_health_channel_required"),
        )
    })
}

/// `POST /channel-health/split`: `{ channelId }`
pub async fn split_sent(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let channel_id = split(&engine, &member.guild_id, channel_in(&body)?).await?;
    Ok(Json(json!({ "ok": true, "channelId": channel_id })).into_response())
}

/// `POST /channel-health/archive`: `{ channelId }`
pub async fn archive_sent(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    put_away(&engine, &member.guild_id, channel_in(&body)?).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

#[derive(Deserialize)]
pub struct ArchiveInPath {
    channel_id: String,
}

/// `POST /channel-health/archives/{channel_id}/restore`
pub async fn restore_sent(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ArchiveInPath { channel_id }): Path<ArchiveInPath>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    restore(&engine, &member, &channel_id).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// The text channel `channel_id` of the server.
fn text_channel<'a>(server: &'a Server, channel_id: &str) -> Option<&'a Channel> {
    let channel = server.channel(channel_id);
    channel.filter(|channel| channel.kind == kind::TEXT)
}

async fn settings_of(db: &ADb, guild_id: &str) -> Result<Option<settings::Model>, DbErr> {
    settings::Entity::find_by_id(guild_id).one(db).await
}

/// Creates a second channel like `channel_id`, with its rules and its category, and gives
/// its identifier.
pub async fn split(engine: &AEngine, guild_id: &str, channel_id: &str) -> Result<String, Failure> {
    let refused = || failed("api.channel_health_not_split");
    let db = &engine.db;
    let server = server::read_again(guild_id).await?;
    let server = (*server).as_ref().ok_or_else(refused)?;
    let source = text_channel(server, channel_id).ok_or_else(refused)?;
    let settings = settings_of(db, guild_id).await?.ok_or_else(refused)?;

    let family = format!("{}-", source.name);
    let others = server.channels.iter();
    let others = others.filter(|other| other.kind == kind::TEXT && other.name.starts_with(&family));
    let number = others.count() + 2;
    let name = settings
        .split_name_template
        .replacen("{name}", &source.name, 1)
        .replacen("{number}", &number.to_string(), 1);
    let lang = language::spoken_on(db, guild_id).await;
    let topic = lang
        .get("bot.x3_chealth_split_topic")
        .replace("{name}", &source.name);
    let reason = lang.get("bot.x3_chealth_split_reason");

    let created = async {
        let rules = channel_changes::settings_of(channel_id).await?.rules;
        let second = ChannelSettings {
            name: Some(name),
            kind: Some(kind::TEXT),
            topic: Some(topic),
            parent_id: source.parent_id().map(str::to_string),
            rules,
            ..ChannelSettings::default()
        };
        channel_changes::create(guild_id, &second, &reason).await
    };
    let created = created.await.map_err(|error: DiscordError| {
        tracing::error!(%error, guild_id, channel_id, "salon non dédoublé");
        refused()
    })?;
    changed(engine, guild_id).await;
    Ok(created.id)
}

/// What reads the server next sees it as it now is.
async fn changed(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    if let Err(error) = server::read_again(guild_id).await {
        tracing::warn!(%error, guild_id, "serveur non relu après le changement d'un salon");
    }
}
