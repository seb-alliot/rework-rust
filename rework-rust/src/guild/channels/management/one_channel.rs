//! `/channels-management/channel/{channel_id}`: a channel renamed or removed on Discord
//! from the dashboard.
use runique::prelude::{serde_json::json, *};

use crate::threads::auto_threads::{Doing, enter};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{
    rights::bot_rights,
    server_content::{channel_changes, channels, server},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use guild_core::{
    access::{InGuild, Own},
    journal,
};

const JOURNAL: &str = "Salons";

const LONGEST_NAME: usize = 100;

#[derive(Deserialize)]
pub struct ChannelInPath {
    channel_id: String,
}

/// `PATCH`, with `{ name }`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ChannelInPath { channel_id }): Path<ChannelInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let name = text(body.get("name"));
    let name = rename(&engine, &member, &channel_id, name).await?;
    Ok(Json(json!({ "success": true, "name": name })).into_response())
}

/// `DELETE`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ChannelInPath { channel_id }): Path<ChannelInPath>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Removing).await?;
    remove_channel(&engine, &member, &channel_id).await?;
    Ok(Json(json!({ "success": true })).into_response())
}

/// Gives the name the channel took.
pub async fn rename(
    engine: &AEngine,
    member: &InGuild,
    channel_id: &str,
    name: &str,
) -> Result<String, Failure> {
    let before = name_of_managed(member, channel_id, "tv_channel_not_editable").await?;
    let name = cut_text(name.trim(), LONGEST_NAME);
    if name.is_empty() {
        let status = StatusCode::BAD_REQUEST;
        return Err(Failure::named(status, "tv_channel_name_invalid", &[]));
    }
    let who = &member.session.username;
    let reason = format!("Renommé depuis le dashboard par {who}");
    channels::rename(channel_id, name, &reason).await?;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Renommage de salon",
        details: &format!("#{before} → #{name}"),
        kind: "Manuel",
        channel_id: Some(channel_id),
    };
    changed(engine, member, entry).await;
    Ok(name.to_string())
}

pub async fn remove_channel(
    engine: &AEngine,
    member: &InGuild,
    channel_id: &str,
) -> Result<(), Failure> {
    let name = name_of_managed(member, channel_id, "tv_channel_not_deletable").await?;
    let who = &member.session.username;
    let reason = format!("Supprimé depuis le dashboard par {who}");
    channel_changes::remove(channel_id, &reason).await?;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Suppression de salon",
        details: &format!("#{name} ({channel_id})"),
        kind: "Manuel",
        channel_id: None,
    };
    changed(engine, member, entry).await;
    Ok(())
}

/// The name of a channel of the server the bot can change; `refusal` otherwise.
async fn name_of_managed(
    member: &InGuild,
    channel_id: &str,
    refusal: &str,
) -> Result<String, Failure> {
    let server = server::read_again(&member.guild_id).await?;
    let known = (*server).as_ref();
    let known = known.and_then(|server| Some((server, server.channel(channel_id)?)));
    let Some((server, channel)) = known else {
        let status = StatusCode::NOT_FOUND;
        return Err(Failure::named(status, "tv_channel_not_found", &[]));
    };
    let bot = bot_rights::on_server(&member.guild_id).await;
    if !bot.is_some_and(|bot| bot.manages(server, channel)) {
        return Err(Failure::named(StatusCode::FORBIDDEN, refusal, &[]));
    }
    Ok(channel.name.clone())
}

/// The page shown next reads the server as it now is.
async fn changed(engine: &AEngine, member: &InGuild, entry: journal::Entry<'_>) {
    let guild_id = member.guild_id.as_str();
    if let Err(error) = server::read_again(guild_id).await {
        tracing::warn!(%error, guild_id, "serveur non relu après un changement de salon");
    }
    forget_server_at_once(engine, guild_id).await;
    journal::note(&engine.db, member, entry).await;
}
