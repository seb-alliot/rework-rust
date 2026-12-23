//! `PATCH /birthdays/config`: how the birthdays are celebrated. When the
//! calendar leaves a channel where it is posted, the bot takes the whole request:
//! it removes the message left behind.
use std::ops::RangeInclusive;

use reqwest::Url;
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::ActiveValue;

use super::{BIRTHDAYS, may_be_given, role_manageable, settings as shown};
use crate::{
    bot::relay::forward_to_bot,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{create_or_change, set_if_sent},
        format::is_discord_id,
        request::json_and_request,
        response::Failure,
        sent_values::{length, whole_in},
    },
    discord::{
        bot_rights::{self, BotRights},
        server::{self, Server},
    },
    entities::{birthday_config as config, rpg_item as item},
    guild::{access::InGuild, features::sections::Sections, journal, network::data_server},
};

const LONGEST_MESSAGE: usize = 1000;
/// Those drawn along with the main one.
const MOST_OTHER_MESSAGES: usize = 10;
const LONGEST_ADDRESS: usize = 500;
const LONGEST_ITEM_ID: usize = 64;
const HOURS: RangeInclusive<i32> = 0..=23;
/// In coins as in experience.
const GIFT: RangeInclusive<i32> = 0..=100_000;

/// A refusal with the text `key` and, for the page to say it its own way, the
/// code of the same name.
fn refusal(key: &str, why: &str) -> Failure {
    let code = key.trim_start_matches("api.");
    Failure::Refused(
        StatusCode::BAD_REQUEST,
        json!({ "error": why, "code": code }),
    )
}

fn wrong(key: &str) -> Failure {
    refusal(key, &t(key))
}

fn over(key: &str, limit: impl ToString) -> Failure {
    refusal(key, &tf(key, &[&limit.to_string()]))
}

fn channel(sent: &Value) -> Result<Option<String>, Failure> {
    let id = sent.as_str().map(str::trim).filter(|id| is_discord_id(id));
    if id.is_none() && !sent.is_null() {
        return Err(wrong("api.bday_bad_channel"));
    }
    Ok(id.map(str::to_string))
}

/// `@everyone` has the identifier of the server: giving it would change
/// nothing.
fn role(sent: &Value, guild_id: &str) -> Result<Option<String>, Failure> {
    let id = sent.as_str().map(str::trim);
    let id = id.filter(|id| is_discord_id(id) && *id != guild_id);
    if id.is_none() && !sent.is_null() {
        return Err(wrong("api.bday_bad_role"));
    }
    Ok(id.map(str::to_string))
}

/// A text of the staff; the usual one takes the place of an empty one.
fn message(sent: &Value) -> Result<Option<String>, Failure> {
    let text = match sent {
        Value::Null => "",
        Value::String(text) => text.trim(),
        _ => return Err(wrong("api.bday_bad_message")),
    };
    if length(text) > LONGEST_MESSAGE {
        return Err(over("api.bday_message_too_long", LONGEST_MESSAGE));
    }
    Ok(Some(text).filter(|text| !text.is_empty()).map(String::from))
}

fn other_messages(sent: &Value) -> Result<Option<Vec<String>>, Failure> {
    let sent = sent
        .as_array()
        .ok_or_else(|| wrong("api.bday_bad_message"))?;
    let mut messages: Vec<String> = Vec::new();
    for text in sent {
        if let Some(text) = message(text)?.filter(|text| !messages.contains(text)) {
            messages.push(text);
        }
    }
    if messages.len() > MOST_OTHER_MESSAGES {
        return Err(over("api.bday_too_many_messages", MOST_OTHER_MESSAGES));
    }
    Ok(Some(messages))
}

fn switch(sent: &Value) -> Result<bool, Failure> {
    sent.as_bool().ok_or_else(|| wrong("api.bday_bad_toggle"))
}

fn gift(sent: &Value) -> Result<i32, Failure> {
    whole_in(sent, &GIFT).ok_or_else(|| over("api.bday_bad_gift", GIFT.end()))
}

/// Whether what is sent takes the setting away.
fn is_nothing(sent: &Value) -> bool {
    sent.is_null() || sent.as_str() == Some("")
}

fn color(sent: &Value) -> Result<Option<String>, Failure> {
    if is_nothing(sent) {
        return Ok(None);
    }
    let is_color = |color: &&str| {
        color.strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
        })
    };
    let color = sent.as_str().map(str::trim).filter(is_color);
    let color = color.ok_or_else(|| wrong("api.bday_bad_color"))?;
    Ok(Some(color.to_ascii_uppercase()))
}

/// The picture Discord shows: an https address, nothing else.
fn picture(sent: &Value) -> Result<Option<String>, Failure> {
    if is_nothing(sent) {
        return Ok(None);
    }
    let is_https = |address: &&str| {
        length(address) <= LONGEST_ADDRESS
            && Url::parse(address).is_ok_and(|address| address.scheme() == "https")
    };
    let address = sent.as_str().map(str::trim).filter(is_https);
    let address = address.ok_or_else(|| wrong("api.bday_bad_image"))?;
    Ok(Some(address.to_string()))
}

fn item_id(sent: &Value) -> Result<Option<String>, Failure> {
    if is_nothing(sent) {
        return Ok(None);
    }
    let is_id = |id: &&str| {
        let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
        id.len() <= LONGEST_ITEM_ID && id.bytes().all(is_allowed)
    };
    let id = sent.as_str().filter(is_id);
    let id = id.ok_or_else(|| wrong("api.bday_bad_item"))?;
    Ok(Some(id.to_string()))
}

/// The settings sent, the others left as they are. The first wrong one, in
/// this order, is the one told.
fn changes_in(sent: &Value, guild_id: &str) -> Result<config::ActiveModel, Failure> {
    let hour = |sent: &Value| whole_in(sent, &HOURS).ok_or_else(|| wrong("api.bday_bad_hour"));
    let changes = config::ActiveModel {
        channel_id: set_if_sent(sent, "channelId", channel)?,
        role_id: set_if_sent(sent, "roleId", |sent| role(sent, guild_id))?,
        message: set_if_sent(sent, "message", message)?,
        extra_messages: set_if_sent(sent, "extraMessages", other_messages)?,
        group_message: set_if_sent(sent, "groupMessage", message)?,
        announce_hour: set_if_sent(sent, "announceHour", hour)?,
        embed_enabled: set_if_sent(sent, "embedEnabled", switch)?,
        embed_color: set_if_sent(sent, "embedColor", color)?,
        image_url: set_if_sent(sent, "imageUrl", picture)?,
        wish_button: set_if_sent(sent, "wishButton", switch)?,
        dm_enabled: set_if_sent(sent, "dmEnabled", switch)?,
        dm_message: set_if_sent(sent, "dmMessage", message)?,
        reminder_channel_id: set_if_sent(sent, "reminderChannelId", channel)?,
        calendar_channel_id: set_if_sent(sent, "calendarChannelId", channel)?,
        gift_coins: set_if_sent(sent, "giftCoins", gift)?,
        gift_xp: set_if_sent(sent, "giftXp", gift)?,
        gift_role_id: set_if_sent(sent, "giftRoleId", |sent| role(sent, guild_id))?,
        gift_item_id: set_if_sent(sent, "giftItemId", item_id)?,
        member_gifts: set_if_sent(sent, "memberGifts", switch)?,
        ..Default::default()
    };
    if changes.is_changed() {
        Ok(changes)
    } else {
        Err(wrong("api.bday_empty"))
    }
}

/// Whether the calendar leaves a channel where its message is posted.
fn leaves_a_calendar(before: Option<&config::Model>, changes: &config::ActiveModel) -> bool {
    let (Some(before), ActiveValue::Set(channel_id)) = (before, &changes.calendar_channel_id)
    else {
        return false;
    };
    let is_set = |id: &Option<String>| id.as_deref().is_some_and(|id| !id.is_empty());
    before.calendar_channel_id != *channel_id
        && is_set(&before.calendar_channel_id)
        && is_set(&before.calendar_message_id)
}

/// Refuses a role, a channel or an item the server doesn't have, and a role to
/// keep that the bot can't give. When Discord doesn't answer, only the item is
/// checked.
async fn check(
    db: &ADb,
    data_id: &str,
    changes: &config::ActiveModel,
    server: Option<&Server>,
    bot: Option<&BotRights>,
) -> Result<(), Failure> {
    fn named(id: &ActiveValue<Option<String>>) -> Option<&str> {
        id.try_as_ref()?.as_deref()
    }
    if let (Some(server), Some(role_id)) = (server, named(&changes.role_id))
        && server.roles.iter().all(|role| role.id != role_id)
    {
        return Err(wrong("api.bday_role_missing"));
    }
    if role_manageable(named(&changes.gift_role_id), server, bot) == Some(false) {
        return Err(wrong("api.bday_gift_role_refused"));
    }
    if let Some(item_id) = named(&changes.gift_item_id) {
        let found = item::Entity::find_by_id(item_id)
            .filter(may_be_given(data_id))
            .count(db)
            .await?;
        if found == 0 {
            return Err(wrong("api.bday_item_missing"));
        }
    }
    let mut channels = [
        &changes.channel_id,
        &changes.reminder_channel_id,
        &changes.calendar_channel_id,
    ]
    .into_iter()
    .filter_map(named);
    if server.is_some_and(|server| channels.any(|id| server.channel(id).is_none())) {
        return Err(wrong("api.bday_channel_missing"));
    }
    Ok(())
}

/// What the journal tells of the settings now in force.
fn told(saved: &config::Model) -> String {
    let id = |id: &Option<String>| id.clone().unwrap_or_else(|| "aucun".to_string());
    let is_on = |on: bool| if on { "oui" } else { "non" };
    let messages = match &saved.message {
        Some(_) => {
            let others = saved.extra_messages.as_deref().unwrap_or_default().len();
            (1 + others).to_string()
        }
        None => "par défaut".to_string(),
    };
    format!(
        "Salon : {}, heure : {} h, rôle : {}, messages : {messages}, embed : {}, vœux : {}, \
         message privé : {}, rappel : {}, calendrier : {}, cadeau : {} pièces, {} XP, \
         rôle offert : {}, objet offert : {}, dons entre membres : {}.",
        id(&saved.channel_id),
        saved.announce_hour,
        id(&saved.role_id),
        is_on(saved.embed_enabled),
        is_on(saved.wish_button),
        is_on(saved.dm_enabled),
        id(&saved.reminder_channel_id),
        id(&saved.calendar_channel_id),
        saved.gift_coins,
        saved.gift_xp,
        id(&saved.gift_role_id),
        id(&saved.gift_item_id),
        is_on(saved.member_gifts),
    )
}

/// `PATCH /birthdays/config`: only what is sent changes.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, BIRTHDAYS).await?;
    let (sent, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    let mut changes = changes_in(&sent, guild_id)?;
    let data_id = data_server(db, guild_id).await;
    let before = config::Entity::find_by_id(data_id.as_str()).one(db).await?;
    if leaves_a_calendar(before.as_ref(), &changes) {
        return Ok(forward_to_bot(request).await);
    }

    let (asked, bot) = tokio::join!(server::server(guild_id), bot_rights::on_server(guild_id));
    let asked = asked.ok();
    let server = asked.as_deref().and_then(Option::as_ref);
    check(db, &data_id, &changes, server, bot.as_ref()).await?;

    if changes.calendar_channel_id.is_set() {
        // Without its key, the calendar is drawn again at the bot's next round.
        changes.calendar_key = Set(None);
    }
    changes.guild_id = Set(data_id);
    let saved = create_or_change(db, changes, &[config::Column::GuildId]).await?;

    let details = told(&saved);
    let entry = journal::Entry {
        module: "Anniversaires",
        action: "Mise à jour configuration Anniversaires",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, guild_id).await;
    let role_manageable = role_manageable(saved.role_id.as_deref(), server, bot.as_ref());
    Ok(Json(json!({
        "config": shown(Some(&saved)),
        "roleManageable": role_manageable,
    }))
    .into_response())
}
