//! What the bot answers a member about their birthday, or writes to them.
use runique::prelude::Lang;

use super::BIRTHDAYS;
use base_discord::requests::messages::{self, Message};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::Call,
    server::servers,
};
use guild_birthdays::dates;

const MONTHS_FR: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];
const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub fn months(lang: Lang) -> &'static [&'static str; 12] {
    match lang {
        Lang::Fr => &MONTHS_FR,
        _ => &MONTHS_EN,
    }
}

/// « 14 juillet », "July 14".
pub fn date_in_words(day: i32, month: i32, lang: Lang) -> String {
    let at = usize::try_from(month - 1).unwrap_or_default();
    let month = months(lang).get(at).copied().unwrap_or_default();
    match lang {
        Lang::Fr => format!("{day} {month}"),
        _ => format!("{month} {day}"),
    }
}

/// Tells the member alone.
pub async fn tell(call: &Call, text: impl Into<String>) -> Result<(), Failed> {
    call.answer_privately(&Message::text(text)).await
}

/// The server of the call when it celebrates birthdays; the member is told otherwise.
pub async fn celebrating_server(call: &Call) -> Result<Option<&str>, Failed> {
    if let Some(guild_id) = call.guild_id.as_deref()
        && servers::runs(&call.engine, guild_id, BIRTHDAYS).await?
    {
        return Ok(Some(guild_id));
    }
    tell(call, said(call.lang, "bday_module_off")).await?;
    Ok(None)
}

pub fn said_of_calendar(is_shown: bool, lang: Lang) -> String {
    let name = if is_shown {
        "bday_calendar_on"
    } else {
        "bday_calendar_off"
    };
    said(lang, name)
}

/// Saves the date of who asks, and nobody else's, then tells them.
pub async fn save_date(
    call: &Call,
    guild_id: &str,
    (day, month): (i32, i32),
    agreed: Option<bool>,
) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let saved = dates::save(db, guild_id, &call.user_id, (day, month), agreed).await?;
    let Some(is_shown) = saved else {
        return tell(call, said(lang, "bday_invalid_date")).await;
    };
    let date = date_in_words(day, month, lang);
    let saved = said_with(lang, "bday_set_success", &[("date", &date)]);
    tell(
        call,
        format!("{saved}\n{}", said_of_calendar(is_shown, lang)),
    )
    .await
}

/// Writes to a member in private. Who closed their messages chose so: nothing fails.
pub async fn write_to(user_id: &str, server_name: &str, text: String, lang: Lang) {
    let sent_from = said_with(lang, "y3_patch_sent_from", &[("server", server_name)]);
    if let Err(refusal) = messages::tell(user_id, Message::text(text), &sent_from).await {
        let why = refusal.in_full();
        runique::prelude::tracing::debug!(user_id, why, "message d'anniversaire non reçu");
    }
}
