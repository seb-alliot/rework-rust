//! `/raid-protection/shield`: the alert level of a server. It never changes by itself.
// Bot: shieldService.ts.
mod displays;
mod levels;
mod measures;

use std::sync::Mutex;

use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{Lang, current_lang, t, with_lang},
};

pub use self::levels::{Level, has_captcha};
use crate::{
    Doing,
    emergency::raid_log,
    enter,
    settings::{of_server, shown_settings},
};
use base_bot::told::after_write::{HELD_NEWCOMERS, tell_bot};
use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message},
    server_content::server::{self, Server},
};
use base_locks::LockAnyway;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::iso_date, sent_values::number};
use entities_protection::raid_protection_config::Model;
use guild_core::{
    access::{InGuild, Own},
    journal, language,
};
use guild_discord_logs::event_channel;
use guild_moderation::bot_texts::said;

/// The level from which the newcomers are held behind the captcha.
const HOLDING: i32 = 2;

/// The servers whose level is being changed: two changes at once would both take note of
/// what there was before, and the second would lose it.
static UNDER_WAY: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

struct Turn(String);

impl Turn {
    /// `None` when a change of the same server isn't over.
    fn taken(guild_id: &str) -> Option<Self> {
        let mut under_way = UNDER_WAY.lock_anyway();
        let is_free = under_way.insert(guild_id.to_string());
        is_free.then(|| Self(guild_id.to_string()))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut under_way = UNDER_WAY.lock_anyway();
        under_way.remove(&self.0);
    }
}

/// What a change of level did.
pub struct Changed {
    pub previous: i32,
    pub level: i32,
    /// What couldn't be done, in the language of the server.
    pub warnings: Vec<String>,
    settings: Model,
}

/// `{ level }`
pub async fn send_level(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let level = number(sent.get("level")).filter(|level| level.fract() == 0.0);
    let level = level.map_or(0, |level| level as i32);
    let changed = set_level(&engine, &member, level).await?;
    let answer = json!({
        "previous": changed.previous,
        "level": changed.level,
        "warnings": changed.warnings,
        "config": shown_settings(&changed.settings),
    });
    Ok(Json(answer).into_response())
}

/// `{ create }`, or `{ channelId }`
pub async fn send_panel(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let is_new = sent.get("create").and_then(Value::as_bool) == Some(true);
    let chosen = sent.get("channelId").and_then(Value::as_str);
    let chosen = (!is_new).then(|| chosen.unwrap_or_default());
    let (channel_id, saved) = publish_panel(&engine, &member, chosen).await?;
    Ok(answer_with_channel(&channel_id, &saved))
}

pub async fn send_status(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let (channel_id, saved) = create_status(&engine, &member).await?;
    Ok(answer_with_channel(&channel_id, &saved))
}

fn answer_with_channel(channel_id: &str, saved: &Model) -> Response {
    let answer = json!({ "channelId": channel_id, "config": shown_settings(saved) });
    Json(answer).into_response()
}

/// Brings the server to `level`, from 5 to 1.
pub async fn set_level(engine: &AEngine, member: &InGuild, level: i32) -> Result<Changed, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let Some(level) = Level::numbered(level) else {
        let why = t("api.raid_shield_level_invalid");
        return Err(Failure::wrong_saying(&why));
    };
    let user_id = &member.session.user_id;
    let changed = change_level(engine, &member.guild_id, level, user_id).await?;
    let action = format!("Shield {} → {}", changed.previous, changed.level);
    let details = changed.warnings.join(" | ");
    journal::note_by_hand(db, member, "RaidProtection", &action, &details).await;
    Ok(changed)
}

/// [`set_level`] for who the bot already let do it.
pub async fn change_level(
    engine: &AEngine,
    guild_id: &str,
    level: Level,
    user_id: &str,
) -> Result<Changed, Failure> {
    let Some(turn) = Turn::taken(guild_id) else {
        let why = t("api.raid_shield_under_way");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    let server = known_server(guild_id).await?;

    // To the end, even when the page is closed meanwhile: a server isn't left half locked.
    let work = bring_to(engine.clone(), turn, server, level, user_id.to_string());
    let work = tokio::spawn(with_lang(current_lang(), work)).await;
    work.unwrap_or_else(|error| {
        tracing::error!(%error, "changement de niveau Shield interrompu");
        let why = t("api.raid_work_broken");
        Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why))
    })
}

/// The server as it is now, not as it was a few seconds ago.
async fn known_server(guild_id: &str) -> Result<Server, Failure> {
    server::ask_server(guild_id).await?.ok_or_else(|| {
        let why = t("api.audit_server_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })
}

async fn bring_to(
    engine: AEngine,
    turn: Turn,
    server: Server,
    level: Level,
    user_id: String,
) -> Result<Changed, Failure> {
    let db = &engine.db;
    let guild_id = server.id();
    let lang = language::spoken_on(db, guild_id).await;
    let before = of_server(db, guild_id).await?;
    let previous = Level::of(&before);
    let applied = measures::apply(db, &server, before, level, (&user_id, lang)).await;
    // What was saved holds even when the rest failed.
    forget_server_at_once(&engine, guild_id).await;
    let (settings, warnings) = applied?;
    raid_log::follow(db, &settings).await;
    drop(turn);

    if previous.number() <= HOLDING && level.number() > HOLDING && has_captcha(&settings) {
        tell_bot(guild_id, HELD_NEWCOMERS);
    }
    if previous != level {
        log_change(db, guild_id, (previous, level), &user_id, lang).await;
        // The name of a channel can wait for minutes: the page doesn't.
        tokio::spawn(displays::refresh(settings.clone(), lang));
    }
    Ok(Changed {
        previous: previous.number(),
        level: level.number(),
        warnings,
        settings,
    })
}

async fn log_change(
    db: &ADb,
    guild_id: &str,
    (previous, level): (Level, Level),
    user_id: &str,
    lang: Lang,
) {
    let (before, after) = (previous.number().to_string(), level.number().to_string());
    let values = [
        ("previous", before.as_str()),
        ("level", &after),
        ("actorId", user_id),
        ("summary", &level.summary(lang)),
    ];
    let way = if level < previous {
        "raised"
    } else {
        "lowered"
    };
    let title = [
        ("emoji", level.emoji()),
        ("level", &after),
        ("name", &level.name(lang)),
    ];
    let embed = Embed {
        title: said(lang, "x8_shield_log_title", &title),
        color: level.color(),
        description: Some(said(lang, &format!("x8_shield_log_{way}"), &values)),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let message = Message::embed(embed);
    event_channel::publish(db, guild_id, "security_shield", None, message).await;
}

/// Posts the panel the team changes the level from, in the `chosen` channel or in a new one
/// only the administrators see.
pub async fn publish_panel(
    engine: &AEngine,
    member: &InGuild,
    chosen: Option<&str>,
) -> Result<(String, Model), Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    known_server(guild_id).await?;
    let channel_id = match chosen {
        Some(chosen) => chosen.to_string(),
        None => displays::create_panel_channel(db, guild_id).await?,
    };
    let saved = post_panel(engine, guild_id, &channel_id).await?;
    Ok((channel_id, saved))
}

/// Posts the panel where it was, or in a new channel once that one is gone, for who the bot
/// already let do it. Gives the channel.
pub async fn post_panel_again(engine: &AEngine, guild_id: &str) -> Result<String, Failure> {
    let db = &engine.db;
    let server = known_server(guild_id).await?;
    let known = of_server(db, guild_id).await?.shield_panel_channel_id;
    let channel_id = match known.filter(|id| server.channel(id).is_some()) {
        Some(channel_id) => channel_id,
        None => displays::create_panel_channel(db, guild_id).await?,
    };
    post_panel(engine, guild_id, &channel_id).await?;
    Ok(channel_id)
}

/// Posts the panel in the channel, for who the bot already let do it. A refusal is in the
/// language of the server.
pub async fn post_panel(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
) -> Result<Model, Failure> {
    let saved = displays::post_panel(&engine.db, guild_id, channel_id).await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(saved)
}

/// Makes the channel whose name says the level.
pub async fn create_status(engine: &AEngine, member: &InGuild) -> Result<(String, Model), Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    known_server(&member.guild_id).await?;
    let made = displays::create_status_channel(db, &member.guild_id).await?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(made)
}
