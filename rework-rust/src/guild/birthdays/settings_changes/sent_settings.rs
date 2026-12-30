//! The settings as sent, read and checked.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
};

use super::bad_request;
use crate::{formulaires::BirthdaySettings, gifts::may_be_given, role_manageable};
use base_database::db::set_if_sent;
use base_discord::{rights::bot_rights::BotRights, server_content::server::Server};
use base_web::response::Failure;
use base_writing::sent_values::whole_in;
use entities_community_life::birthday_config as config;
use entities_games::rpg_item as item;
use form_shared::first_refusal;
use guild_core::network::data_server_of;

pub(super) const CALENDAR_CHANNEL: &str = "calendar_channel_id";

/// Why the form of the page is refused: the key of a text, or what Runique says.
pub fn why_refused(form: &BirthdaySettings) -> Failure {
    let why = first_refusal(form.forms());
    if why.starts_with("api.bday_") {
        bad_request(&why)
    } else {
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    }
}

/// The text sent for the column `name`; `wrong_kind` refuses what isn't one.
fn text(name: &str, sent: &Value, wrong_kind: &str) -> Result<Option<String>, Failure> {
    let text = match sent {
        Value::Null => return Ok(None),
        Value::String(text) => text.trim(),
        _ => return Err(bad_request(wrong_kind)),
    };
    // Empty takes the setting away.
    if text.is_empty() {
        return Ok(None);
    }
    match BirthdaySettings::refusal_of(name, text) {
        Some(why) => Err(bad_request(why)),
        None => Ok(Some(text.to_string())),
    }
}

/// An identifier: only `null` takes it away.
pub(super) fn id(name: &str, sent: &Value, why: &str) -> Result<Option<String>, Failure> {
    let id = text(name, sent, why)?;
    if id.is_none() && !sent.is_null() {
        return Err(bad_request(why));
    }
    Ok(id)
}

fn channel(name: &str, sent: &Value) -> Result<Option<String>, Failure> {
    id(name, sent, "api.bday_bad_channel")
}

fn role(name: &str, sent: &Value) -> Result<Option<String>, Failure> {
    id(name, sent, "api.bday_bad_role")
}

/// A text of the staff; the usual one takes the place of an empty one.
pub(super) fn message(sent: &Value) -> Result<Option<String>, Failure> {
    text("message", sent, "api.bday_bad_message")
}

fn other_messages(sent: &Value) -> Result<Option<Vec<String>>, Failure> {
    let bad = || bad_request("api.bday_bad_message");
    let sent = sent.as_array().ok_or_else(bad)?;
    let texts = sent.iter().filter(|text| !text.is_null());
    let texts: Option<Vec<&str>> = texts.map(Value::as_str).collect();
    let messages = BirthdaySettings::extra_messages_in(&texts.ok_or_else(bad)?);
    messages.map(Some).map_err(bad_request)
}

fn switch(sent: &Value) -> Result<bool, Failure> {
    sent.as_bool()
        .ok_or_else(|| bad_request("api.bday_bad_toggle"))
}

fn gift(sent: &Value) -> Result<i32, Failure> {
    whole_in(sent, &(0..=BirthdaySettings::MOST_GIVEN))
        .ok_or_else(|| bad_request("api.bday_bad_gift"))
}

fn boost(sent: &Value) -> Result<f64, Failure> {
    let boost = sent.as_f64().and_then(BirthdaySettings::boost_in);
    boost.ok_or_else(|| bad_request("api.bday_bad_gift"))
}

fn hour(sent: &Value) -> Result<i32, Failure> {
    whole_in(sent, &(0..=BirthdaySettings::LAST_HOUR))
        .ok_or_else(|| bad_request("api.bday_bad_hour"))
}

fn color(sent: &Value) -> Result<Option<String>, Failure> {
    let color = text("embed_color", sent, "api.bday_bad_color")?;
    Ok(color.map(|color| color.to_ascii_uppercase()))
}

/// The settings sent, the others left as they are. The first wrong one, in
/// this order, is the one told.
pub(crate) fn changes_in(sent: &Value) -> Result<config::ActiveModel, Failure> {
    let changes = config::ActiveModel {
        channel_id: set_if_sent(sent, "channelId", |sent| channel("channel_id", sent))?,
        role_id: set_if_sent(sent, "roleId", |sent| role("role_id", sent))?,
        message: set_if_sent(sent, "message", message)?,
        extra_messages: set_if_sent(sent, "extraMessages", other_messages)?,
        group_message: set_if_sent(sent, "groupMessage", message)?,
        announce_hour: set_if_sent(sent, "announceHour", hour)?,
        embed_enabled: set_if_sent(sent, "embedEnabled", switch)?,
        embed_color: set_if_sent(sent, "embedColor", color)?,
        image_url: set_if_sent(sent, "imageUrl", |sent| {
            text("image_url", sent, "api.bday_bad_image")
        })?,
        wish_button: set_if_sent(sent, "wishButton", switch)?,
        dm_enabled: set_if_sent(sent, "dmEnabled", switch)?,
        dm_message: set_if_sent(sent, "dmMessage", message)?,
        reminder_channel_id: set_if_sent(sent, "reminderChannelId", |sent| {
            channel("reminder_channel_id", sent)
        })?,
        calendar_channel_id: set_if_sent(sent, "calendarChannelId", |sent| {
            channel("calendar_channel_id", sent)
        })?,
        gift_coins: set_if_sent(sent, "giftCoins", gift)?,
        gift_xp: set_if_sent(sent, "giftXp", gift)?,
        gift_xp_boost: set_if_sent(sent, "giftXpBoost", boost)?,
        gift_role_id: set_if_sent(sent, "giftRoleId", |sent| role("gift_role_id", sent))?,
        gift_item_id: set_if_sent(sent, "giftItemId", |sent| {
            text("gift_item_id", sent, "api.bday_bad_item")
        })?,
        member_gifts: set_if_sent(sent, "memberGifts", switch)?,
        ..Default::default()
    };
    if changes.is_changed() {
        Ok(changes)
    } else {
        Err(bad_request("api.bday_empty"))
    }
}

/// The channel and the message a calendar moved to `channel_id` leaves behind.
pub(super) fn left_behind(
    before: Option<&config::Model>,
    channel_id: Option<&str>,
) -> Option<(String, String)> {
    let before = before.filter(|before| before.calendar_channel_id.as_deref() != channel_id)?;
    let set = |id: &Option<String>| id.clone().filter(|id| !id.is_empty());
    set(&before.calendar_channel_id).zip(set(&before.calendar_message_id))
}

/// Refuses a role, a channel or an item the server doesn't have, and a role to
/// keep that the bot can't give. When Discord doesn't answer, only the item is
/// checked. `named`: what the column of this name is changed to.
pub(super) async fn check(
    db: &ADb,
    guild_id: &str,
    named: impl Fn(&str) -> Option<String>,
    server: Option<&Server>,
    bot: Option<&BotRights>,
) -> Result<(), Failure> {
    let role_id = named("role_id");
    let gift_role_id = named("gift_role_id");
    // `@everyone` has the identifier of the server: giving it would change nothing.
    let mut roles = [&role_id, &gift_role_id].into_iter().flatten();
    if roles.any(|id| id == guild_id) {
        return Err(bad_request("api.bday_bad_role"));
    }
    if let (Some(server), Some(role_id)) = (server, &role_id)
        && server.roles.iter().all(|role| role.id != *role_id)
    {
        return Err(bad_request("api.bday_role_missing"));
    }
    if role_manageable(gift_role_id.as_deref(), server, bot) == Some(false) {
        return Err(bad_request("api.bday_gift_role_refused"));
    }
    let channel_ids = ["channel_id", "reminder_channel_id", CALENDAR_CHANNEL].map(&named);
    if let Some(item_id) = named("gift_item_id") {
        let data_id = data_server_of(db, guild_id, item::Entity).await;
        let found = item::Entity::find_by_id(item_id)
            .filter(may_be_given(&data_id))
            .count(db)
            .await?;
        if found == 0 {
            return Err(bad_request("api.bday_item_missing"));
        }
    }
    let mut channels = channel_ids.iter().flatten();
    if server.is_some_and(|server| channels.any(|id| server.channel(id).is_none())) {
        return Err(bad_request("api.bday_channel_missing"));
    }
    Ok(())
}
