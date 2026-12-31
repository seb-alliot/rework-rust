//! `PATCH /confessions/config`: where the members confide, how long they wait, and
//! what the staff sees of it.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
};

use super::{CONFESSIONS, SavedSettings, refused, settings::Settings, unknown_server};
use crate::formulaires::ConfessionSettings;
use base_database::server_part::ServerPart;
use base_discord::{
    DiscordError,
    rights::permissions::ADMINISTRATOR,
    server_content::{
        channels::{self, Found},
        server::{self, Server},
    },
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use form_shared::why_refused;
use guild_core::{access::InGuild, features::sections::Sections, journal};

fn bad_request(code: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, code)
}

/// The settings sent: all of them, or nothing is saved.
fn sent_settings(sent: &Value) -> Option<Settings> {
    let channel = |name: &str| match sent.get(name)? {
        Value::Null => Some(None),
        Value::String(id) if id.is_empty() => Some(None),
        Value::String(id) if is_discord_id(id) => Some(Some(id.clone())),
        _ => None,
    };
    let seconds = |name: &str| {
        let seconds = sent.get(name)?.as_f64()?.round();
        Some(seconds.clamp(0.0, ConfessionSettings::LONGEST_WAIT.into()) as i32)
    };
    let is_on = |name: &str| sent.get(name)?.as_bool();
    Some(Settings {
        channel_id: channel("channelId")?,
        log_channel_id: channel("logChannelId")?,
        cooldown_seconds: seconds("cooldownSeconds")?,
        reply_cooldown_seconds: seconds("replyCooldownSeconds")?,
        show_author: is_on("showAuthor")?,
        review_enabled: is_on("reviewEnabled")?,
    })
}

/// Refuses the settings `wanted` that this member can't choose, or that would let the
/// name of an author, or a text not published yet, be read by everyone.
async fn check(db: &ADb, member: &InGuild, wanted: &Settings) -> Result<(), Failure> {
    let guild_id = member.guild_id.as_str();
    let saved = Settings::of_server(db, guild_id).await?;
    let saved = saved.ok_or_else(unknown_server)?;
    // Who may see a channel is read as it is now.
    let known = server::read_again(guild_id).await?;
    let server = (*known).as_ref().ok_or_else(unknown_server)?;

    // Showing the authors, or moving the log that names them, is the same as reading
    // their names.
    let shows_more =
        wanted.show_author && (!saved.show_author || saved.log_channel_id != wanted.log_channel_id);
    if shows_more {
        let who = server::ask_member(guild_id, &member.session.user_id).await?;
        if !who.is_some_and(|who| server.grants(&who, ADMINISTRATOR)) {
            return Err(refused(StatusCode::FORBIDDEN, "conf_admin_only"));
        }
    }
    match unfit_channel(guild_id, server, wanted).await? {
        Some(why) => Err(bad_request(&format!("conf_{}", why.name()))),
        None => Ok(()),
    }
}

/// What is wrong with the channels chosen.
#[derive(Clone, Copy)]
pub enum Unfit {
    /// The bot can't write in the channel of the confessions.
    Channel,
    Log,
    LogNotPrivate,
    LogMissing,
}

impl Unfit {
    /// The end of the names its texts have: `api.conf_…`, `bot.conf_err_…`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Channel => "channel_unavailable",
            Self::Log => "log_unavailable",
            Self::LogNotPrivate => "log_not_private",
            Self::LogMissing => "log_required",
        }
    }
}

async fn unfit_channel(
    guild_id: &str,
    server: &Server,
    wanted: &Settings,
) -> Result<Option<Unfit>, DiscordError> {
    if let Some(channel_id) = &wanted.channel_id
        && channels::to_write_in(guild_id, channel_id).await?.is_none()
    {
        return Ok(Some(Unfit::Channel));
    }
    let Some(log_id) = &wanted.log_channel_id else {
        let is_needed = wanted.review_enabled || wanted.show_author;
        return Ok(is_needed.then_some(Unfit::LogMissing));
    };
    let Some(log) = channels::to_write_in(guild_id, log_id).await? else {
        return Ok(Some(Unfit::Log));
    };
    let is_private = wanted.channel_id.as_ref() != Some(log_id) && is_hidden(server, &log);
    Ok((!is_private).then_some(Unfit::LogNotPrivate))
}

/// The settings an administrator chose with `/confession setup`; nothing is saved when a
/// channel doesn't fit. That they are one is for the caller to check.
pub async fn save_from_command(
    engine: &AEngine,
    guild_id: &str,
    wanted: &Settings,
) -> Result<Option<Unfit>, Failure> {
    let known = server::read_again(guild_id).await?;
    let server = (*known).as_ref().ok_or_else(unknown_server)?;
    let unfit = unfit_channel(guild_id, server, wanted).await?;
    if unfit.is_none() {
        guild_core::save(&engine.db, guild_id, wanted.columns()).await?;
        forget_server_at_once(engine, guild_id).await;
    }
    Ok(unfit)
}

/// Whether `channel` is closed to who has no role. A thread is as open as its channel.
pub(crate) fn is_hidden(server: &Server, channel: &Found) -> bool {
    let place = if channel.is_thread() {
        channel.parent_id.as_deref()
    } else {
        Some(channel.id.as_str())
    };
    let place = place.and_then(|id| server.channel(id));
    place.is_some_and(|place| !server.is_open(place))
}

/// Says in the journal what was saved, and to the bot that it changed.
async fn finish(engine: &AEngine, member: &InGuild, saved: Settings) -> Response {
    let channel = |id: &Option<String>| id.clone().unwrap_or_else(|| "aucun".to_string());
    let yes = |is_on: bool| if is_on { "oui" } else { "non" };
    let details = format!(
        "Salon : {}, journal : {}, délai : {} s, délai des réponses : {} s, \
         validation : {}, auteur affiché au staff : {}.",
        channel(&saved.channel_id),
        channel(&saved.log_channel_id),
        saved.cooldown_seconds,
        saved.reply_cooldown_seconds,
        yes(saved.review_enabled),
        yes(saved.show_author),
    );
    let action = "Mise à jour configuration Confessions";
    journal::note_by_hand(&engine.db, member, "Confessions", action, &details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Json(SavedSettings { config: saved }).into_response()
}

/// The settings of the page.
pub async fn save(
    engine: &AEngine,
    member: &InGuild,
    form: ValidationForm<ConfessionSettings>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, member, CONFESSIONS).await?;
    let wanted = form.settings();
    check(db, member, &wanted).await?;
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    Ok(finish(engine, member, wanted).await)
}

pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, CONFESSIONS).await?;
    let wanted = sent_settings(&sent).ok_or_else(|| bad_request("conf_invalid"))?;
    check(db, &member, &wanted).await?;
    guild_core::save(db, &member.guild_id, wanted.columns()).await?;
    Ok(finish(&engine, &member, wanted).await)
}
