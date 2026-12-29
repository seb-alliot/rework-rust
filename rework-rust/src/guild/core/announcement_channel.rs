//! The channel a module announces in, made in one click: the members read it, the
//! bot alone writes there.
use runique::{
    prelude::*,
    translation::{Lang, t, tf},
};

use super::{access::InGuild, language, provisioning::Pause};
use base_discord::{
    requests::changes::Target,
    rights::{
        permissions::{
            EMBED_LINKS, MANAGE_CHANNELS, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL,
        },
        reach::BotReach,
    },
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        channels,
        server::{bot_id, kind},
    },
};
use base_web::response::Failure;

/// How the member is named when their session has no name.
const UNNAMED: &str = "Utilisateur";

/// The texts of the bot a channel is made with, by their keys.
pub struct Wanted<'a> {
    pub name: &'a str,
    /// Holds `{user}`.
    pub reason: &'a str,
}

pub struct AnnouncementChannel {
    pub id: String,
    pub name: String,
    /// Made now, or already there.
    pub created: bool,
    /// The language of the server: its members read the channel.
    pub lang: Lang,
}

/// The channel `known` when messages can still be posted there, any that takes them:
/// another one would only double it. Else one made as `wanted`.
///
/// Refused right after the last one made (`key`, see [`Pause`]), and when the bot
/// can't make channels. To be called while holding `UnderWay` for the same `key`.
pub async fn keep_or_make(
    engine: &AEngine,
    member: &InGuild,
    key: &str,
    known: Option<&str>,
    wanted: Wanted<'_>,
) -> Result<AnnouncementChannel, Failure> {
    let guild_id = member.guild_id.as_str();
    if let Some(pause) = Pause::running(engine, key).await {
        let minutes = pause.minutes().to_string();
        let why = tf("api.channel_just_made", &[&pause.by, &minutes]);
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why));
    }
    if !BotReach::on(guild_id).await?.has(MANAGE_CHANNELS) {
        let why = t("api.ticket_setup_no_permission");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let lang = language::spoken_on(&engine.db, guild_id).await;
    let found = match known.filter(|id| !id.is_empty()) {
        Some(id) => channels::read(id).await?,
        None => None,
    };
    let found = found.filter(|found| {
        found.takes_messages() && !found.is_thread() && found.guild_id.as_deref() == Some(guild_id)
    });
    if let Some(found) = found {
        return Ok(AnnouncementChannel {
            id: found.id,
            name: found.name,
            created: false,
            lang,
        });
    }

    let reads = VIEW_CHANNEL | READ_MESSAGE_HISTORY;
    let writes = reads | SEND_MESSAGES | EMBED_LINKS;
    let bot_id = bot_id().await?;
    let settings = ChannelSettings {
        name: Some(lang.get(wanted.name).into_owned()),
        kind: Some(kind::TEXT),
        // Closed to everyone means closed to the bot too, without a rule of its own.
        rules: Some(vec![
            NewRule::new(Target::Role(guild_id), reads, SEND_MESSAGES),
            NewRule::new(Target::Member(&bot_id), writes, 0),
        ]),
        ..ChannelSettings::default()
    };
    let session = &member.session;
    let by = format!("{} ({})", name_of(member), session.user_id);
    let reason = lang.get(wanted.reason).replace("{user}", &by);
    let made = channel_changes::create(guild_id, &settings, &reason).await?;
    Ok(AnnouncementChannel {
        id: made.id,
        name: made.name,
        created: true,
        lang,
    })
}

/// Keeps another one from being made in the next minutes. Once the channel is saved:
/// a failure before that may be tried again at once.
pub async fn pause(engine: &AEngine, member: &InGuild, key: &str) {
    Pause::start(engine, key, name_of(member)).await;
}

fn name_of(member: &InGuild) -> &str {
    match member.session.username.as_str() {
        "" => UNNAMED,
        username => username,
    }
}
