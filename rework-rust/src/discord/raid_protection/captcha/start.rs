//! Putting a member behind the captcha: the role that holds them, then their challenge.
// Bot: captchaService.ts, `startCaptchaChallenge`.
use runique::{chrono::TimeDelta, prelude::*};

use super::{Captcha, challenge, chance, journal, keypad, sessions};
use crate::{refused, voice_captcha};
use base_database::db::now;
use base_discord::{
    members::roles,
    rights::{permissions::MANAGE_ROLES, reach::BotReach},
    server_content::server::Member,
};
use base_writing::sent_values::date_in;
use discord_shared::{failures::Failed, turns::wait_for_turn};
use entities_protection::captcha_session::{ActiveModel, Entity, Model as Session};
use guild_moderation::bot_texts::said;

const TYPED_LENGTH: usize = 6;
/// How long a member is held without a challenge: an alert can last.
const HELD_FOR: TimeDelta = TimeDelta::days(30);

/// Why a member already in goes through it again.
pub struct SentBack<'a> {
    /// Taken now, given back once they pass.
    pub role_ids: Vec<String>,
    pub reason: &'a str,
}

/// Nothing but a word to the staff when the captcha can't work.
pub async fn start(
    captcha: &Captcha<'_>,
    member: &Member,
    is_held: bool,
    sent_back: Option<SentBack<'_>>,
) -> Result<(), Failed> {
    if member.user.bot {
        return Ok(());
    }
    let Some(unverified_role_id) = usable_role(captcha).await? else {
        return Ok(());
    };
    let (guild_id, user_id) = (captcha.guild_id(), member.id());
    let _turn = wait_for_turn(sessions::turn_name(guild_id, user_id)).await;

    let why = said(captcha.lang, "x7_captcha_role_reason_required", &[]);
    if let Err(error) = roles::give(guild_id, user_id, unverified_role_id, &why).await {
        tracing::error!(%error, guild_id, user_id, "rôle non vérifié non donné");
    }
    let session = open(captcha, member, is_held, sent_back.as_ref()).await?;
    // The list is written before they are taken.
    if let Some(sent_back) = &sent_back {
        let taken: Vec<&str> = sent_back.role_ids.iter().map(String::as_str).collect();
        let given = [unverified_role_id];
        roles::give_and_take(guild_id, user_id, &given, &taken, sent_back.reason)
            .await
            .map_err(refused)?;
    }
    if is_held {
        return Ok(());
    }
    challenge::send(captcha, &session).await
}

/// The role that holds the newcomers, once the captcha has all it needs. A box ticked that
/// does nothing must not go unnoticed.
async fn usable_role<'a>(captcha: &Captcha<'a>) -> Result<Option<&'a str>, Failed> {
    let lang = captcha.lang;
    let role_id = captcha.unverified_role_id();
    let needed = [
        (captcha.channel_id(), "x7_captcha_missing_channel"),
        (role_id, "x7_captcha_missing_role"),
    ];
    let missing = needed.iter().filter(|(chosen, _)| chosen.is_none());
    let missing: Vec<String> = missing.map(|(_, key)| said(lang, key, &[])).collect();
    if !missing.is_empty() {
        let missing = missing.join(&said(lang, "x7_captcha_and", &[]));
        let values = [("missing", missing.as_str())];
        let problem = said(lang, "x7_captcha_unusable_missing", &values);
        journal::report(captcha, problem).await;
        return Ok(None);
    }
    let reach = BotReach::on(captcha.guild_id()).await.map_err(refused)?;
    if !reach.has(MANAGE_ROLES) {
        let problem = said(lang, "x7_captcha_unusable_permission", &[]);
        journal::report(captcha, problem).await;
        return Ok(None);
    }
    Ok(role_id)
}

/// The new session of the member, in place of those they had.
async fn open(
    captcha: &Captcha<'_>,
    member: &Member,
    is_held: bool,
    sent_back: Option<&SentBack<'_>>,
) -> Result<Session, Failed> {
    let db = captcha.db();
    let (guild_id, user_id) = (captcha.guild_id(), member.id());
    // The roles a session of this stay still holds follow, or they would be lost.
    let joined_at = member.joined_at.as_deref().and_then(date_in);
    let joined_at = joined_at.unwrap_or_default();
    let earlier: Option<Session> = search!(Entity =>
        GuildId eq guild_id, UserId eq user_id, Reverify eq true, CreatedAt gte joined_at,
        Status in [sessions::PENDING, sessions::FROZEN], desc CreatedAt)
    .first(db)
    .await?;
    let is_sent_back = sent_back.is_some() || earlier.is_some();
    let mut held = earlier
        .and_then(|earlier| earlier.held_role_ids)
        .unwrap_or_default();
    for role_id in sent_back.iter().flat_map(|sent_back| &sent_back.role_ids) {
        if !held.contains(role_id) {
            held.push(role_id.clone());
        }
    }
    sessions::close_all(db, guild_id, user_id).await?;

    let is_pressed = !is_held && captcha.settings.captcha_mode == sessions::KEYPAD;
    let is_said = !is_held && voice_captcha::can_take_one(captcha).await;
    let (mode, code) = if is_pressed {
        let code = chance::code(chance::SYMBOLS, keypad::CODE_LENGTH)?;
        (sessions::KEYPAD, code)
    } else if is_said {
        (sessions::VOICE, voice_captcha::new_code()?)
    } else {
        let code = chance::code(chance::SYMBOLS, TYPED_LENGTH)?;
        (sessions::IMAGE, code)
    };
    let mixed = is_pressed.then(|| keypad::mixed_for(&code)).transpose()?;
    let (status, expires_at) = if is_held {
        (sessions::FROZEN, now() + HELD_FOR)
    } else {
        (sessions::PENDING, captcha.ends_at())
    };
    let opened = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        code: Set(code),
        status: Set(status.to_string()),
        mode: Set(mode.to_string()),
        keypad: Set(mixed),
        reverify: Set(is_sent_back),
        held_role_ids: Set(Some(held)),
        // Said by voice, the time to answer only starts with their turn.
        awaiting_turn: Set(is_said),
        expires_at: Set(expires_at),
        ..<ActiveModel as Default>::default()
    };
    Ok(opened.insert(db).await?)
}
