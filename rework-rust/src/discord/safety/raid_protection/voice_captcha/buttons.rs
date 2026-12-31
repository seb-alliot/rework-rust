//! The buttons under the challenge: ready to listen, say it again, or have the picture.
// Bot: interactionHandler.ts, `vcaptcha:`, with `enqueueMember` and `replayCode`.
use runique::prelude::DbErr;

use super::{
    as_picture,
    line::{self, Again, Refused},
    most_waiting, room, run, to_hear, wait_behind,
};
use crate::{
    captcha::{Captcha, decision::is_in_force, sessions},
    settings,
};
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_moderation::bot_texts::said;

pub const PREFIX: &str = "vcaptcha:";
pub(super) const START: &str = "vcaptcha:start";
pub(super) const REPEAT: &str = "vcaptcha:repeat";
pub(super) const FALLBACK: &str = "vcaptcha:fallback";

/// What becomes of who wants to hear their code.
enum Listening {
    /// Their place in the line, from 1.
    At(usize),
    /// Said again where they are.
    Now,
    /// In the language of the server.
    Refused(String),
}

pub async fn press(call: &ComponentCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let answer = answered(call).await?;
    call.edit_answer(&Message::text(answer)).await
}

async fn answered(call: &ComponentCall) -> Result<String, Failed> {
    let (db, user_id, lang) = (&call.engine.db, call.user_id.as_str(), call.lang);
    let (Some(guild_id), Some(_)) = (call.guild_id.as_deref(), &call.member) else {
        return Ok(said(lang, "x2_ih_vcaptcha_member_missing", &[]));
    };
    let settings = settings::read(db, guild_id).await?;
    let Some(settings) = settings.filter(is_in_force) else {
        return Ok(said(lang, "x2_ih_vcaptcha_inactive", &[]));
    };
    let Some(session) = sessions::pending_of(db, guild_id, user_id).await? else {
        return Ok(said(lang, "x2_ih_vcaptcha_none_pending", &[]));
    };
    let captcha = Captcha::of(&call.engine, &settings).await;
    let listening = match call.custom_id.as_str() {
        START => into_line(&captcha, user_id).await?,
        REPEAT => again(&captcha, user_id).await?,
        FALLBACK => {
            line::leave(guild_id, user_id);
            as_picture::show(&captcha, &session).await?;
            return Ok(said(lang, "x2_ih_vcaptcha_fallback_sent", &[]));
        }
        _ => return Ok(said(lang, "x2_ih_unknown_action", &[])),
    };
    Ok(match listening {
        Listening::Now => said(lang, "x2_ih_vcaptcha_replay", &[]),
        Listening::At(1) => said(lang, "x2_ih_vcaptcha_soon", &[]),
        Listening::At(place) => {
            let seconds = wait_behind(&settings, place - 1).to_string();
            let values = [("position", &*place.to_string()), ("seconds", &seconds)];
            said(lang, "x2_ih_vcaptcha_position", &values)
        }
        Listening::Refused(reason) => {
            let values = [("reason", reason.as_str())];
            said(lang, "x2_ih_vcaptcha_queue_failed", &values)
        }
    })
}

/// Who still is in the channel hears it there; the others go back to the line.
async fn again(captcha: &Captcha<'_>, user_id: &str) -> Result<Listening, DbErr> {
    match line::ask_again(captcha.guild_id(), user_id) {
        Again::Now => Ok(Listening::Now),
        Again::TooMany => {
            let reason = said(captcha.lang, "x9_vcaptcha_replay_limit", &[]);
            Ok(Listening::Refused(reason))
        }
        Again::NotTheirTurn => into_line(captcha, user_id).await,
    }
}

/// The member doesn't wait in the voice channel: they only enter it when called.
async fn into_line(captcha: &Captcha<'_>, user_id: &str) -> Result<Listening, DbErr> {
    let (guild_id, lang) = (captcha.guild_id(), captcha.lang);
    let refused = |key: &str| Ok(Listening::Refused(said(lang, key, &[])));
    if line::is_in(guild_id, user_id) {
        return refused("x9_vcaptcha_already_queued");
    }
    if let Err(reason) = room::usable(captcha).await {
        return Ok(Listening::Refused(reason));
    }
    let most = most_waiting(captcha.settings);
    if line::length(guild_id) >= most {
        return refused("x9_vcaptcha_queue_full");
    }
    // One turned into a picture isn't said any more.
    if to_hear(captcha, user_id).await?.is_none() {
        return refused("x9_vcaptcha_no_session");
    }
    match line::enter(guild_id, user_id, most) {
        Ok(place) => {
            run::begin(captcha);
            Ok(Listening::At(place))
        }
        Err(Refused::AlreadyIn) => refused("x9_vcaptcha_already_queued"),
        Err(Refused::Full) => refused("x9_vcaptcha_queue_full"),
    }
}
