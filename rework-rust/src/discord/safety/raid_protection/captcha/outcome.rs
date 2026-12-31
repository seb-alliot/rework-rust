//! How a captcha ends: the member let in with what they are owed, or turned away.
// Bot: captchaService.ts, `completeCaptcha` and `applyFailAction`.
use runique::{chrono::TimeDelta, prelude::*};

use super::{Captcha, journal, keypad, sessions};
use crate::kept_roles;
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::{
    DiscordError,
    members::{roles, sanctions},
    requests::messages,
    rights::reach::BotReach,
    server_content::server::Member,
};
use discord_shared::checks::failures::Failed;
use entities_protection::captcha_session::{ActiveModel, Model as Session};
use guild_moderation::bot_texts::said;
use guild_raid_protection::arrivals::tell_refused;

/// What a wrong code led to.
pub enum Mistake {
    /// The session as it is now, and how many attempts are left.
    Left(Session, i32),
    Last(Session),
    /// Another answer came first.
    Overtaken,
}

/// One attempt less, on a keypad mixed again.
pub async fn count_mistake(captcha: &Captcha<'_>, session: Session) -> Result<Mistake, Failed> {
    let attempts = session.attempts + 1;
    let left = captcha.settings.captcha_max_attempts - attempts;
    let is_last = left <= 0;
    let mixed = match &session.keypad {
        Some(_) if !is_last => Some(keypad::mixed_for(&session.code)?),
        kept => kept.clone(),
    };
    let status = if is_last {
        sessions::FAILED
    } else {
        sessions::PENDING
    };
    let changes = ActiveModel {
        attempts: Set(attempts),
        input: Set(String::new()),
        keypad: Set(mixed.clone()),
        status: Set(status.to_string()),
        ..<ActiveModel as Default>::default()
    };
    if !sessions::change(captcha.db(), &session, changes).await? {
        return Ok(Mistake::Overtaken);
    }
    let session = Session {
        attempts,
        input: String::new(),
        keypad: mixed,
        status: status.to_string(),
        ..session
    };
    Ok(if is_last {
        Mistake::Last(session)
    } else {
        Mistake::Left(session, left)
    })
}

/// Lets the member in, once their session is closed. `false` when their role couldn't be
/// given: they stay behind the other one, where the staff sees them.
pub async fn passed(captcha: &Captcha<'_>, session: &Session, member: Option<&Member>) -> bool {
    let time_taken = written_time(now() - started_at(captcha, session));
    let user_id = session.user_id.as_str();
    remove_challenge(captcha, session).await;

    let is_let_in = open_to(captcha, user_id).await;
    if is_let_in {
        give_back_held(captcha, session).await;
    }
    // Sent back to the captcha isn't arriving: neither former roles nor welcome.
    if is_let_in && !session.reverify {
        welcome(captcha, user_id, member).await;
    }
    let (lang, key) = (
        captcha.lang,
        format!("x7_captcha_kind_{}", session.mode.to_lowercase()),
    );
    let values = [
        ("user", user_id),
        ("kind", &said(lang, &key, &[])),
        ("elapsed", &time_taken),
    ];
    let key = if is_let_in {
        "x7_captcha_log_solved"
    } else {
        "x7_captcha_log_solved_norole"
    };
    journal::log(captcha, key, &values).await;
    is_let_in
}

/// The role of the verified, then the end of the other one: only in this order does a role
/// the bot can't give leave the member one of the two.
async fn open_to(captcha: &Captcha<'_>, user_id: &str) -> bool {
    let (guild_id, lang) = (captcha.guild_id(), captcha.lang);
    let why = said(lang, "x7_captcha_role_reason_passed", &[]);
    if let Some(role_id) = captcha.verified_role_id()
        && let Err(error) = roles::give(guild_id, user_id, role_id, &why).await
    {
        tracing::error!(%error, guild_id, user_id, "rôle vérifié non donné");
        let problem = said(lang, "x7_captcha_verified_role_unassignable", &[]);
        journal::report(captcha, problem).await;
        return false;
    }
    if let Some(role_id) = captcha.unverified_role_id()
        && let Err(error) = roles::take(guild_id, user_id, role_id, &why).await
    {
        tracing::warn!(%error, guild_id, user_id, "rôle non vérifié non retiré");
    }
    true
}

/// One by one: writing the whole list would undo what is given at the same time.
async fn give_back_held(captcha: &Captcha<'_>, session: &Session) {
    const WHY: &str = "Captcha réussi : rôles rendus";

    let held = session.held_role_ids.as_deref().unwrap_or_default();
    if held.is_empty() {
        return;
    }
    let (guild_id, user_id) = (captcha.guild_id(), session.user_id.as_str());
    let given = async {
        let reach = BotReach::on(guild_id).await?;
        for role_id in held.iter().filter(|role_id| reach.may_give(role_id)) {
            if let Err(error) = roles::give(guild_id, user_id, role_id, WHY).await {
                tracing::error!(%error, guild_id, user_id, role_id, "rôle retenu non rendu");
            }
        }
        Ok::<_, DiscordError>(())
    };
    if let Err(error) = given.await {
        tracing::error!(%error, guild_id, user_id, ?held, "rôles retenus non rendus");
    }
}

async fn welcome(captcha: &Captcha<'_>, user_id: &str, member: Option<&Member>) {
    let guild_id = captcha.guild_id();
    if let Some(member) = member
        && let Err(failure) = kept_roles::give_back(captcha.engine, captcha.settings, member).await
    {
        tracing::error!(%failure, guild_id, user_id, "anciens rôles non rendus");
    }
    let passed = BusinessEvent::VerificationPassed {
        user_id: user_id.to_string(),
        method: "CAPTCHA",
    };
    announce(guild_id, &passed);
}

/// The attempts are over.
pub async fn failed(captcha: &Captcha<'_>, session: &Session) {
    remove_challenge(captcha, session).await;
    let action = turn_away(captcha, &session.user_id, "x7_captcha_fail_reason_attempts").await;
    let attempts = session.attempts.to_string();
    let values = [
        ("user", session.user_id.as_str()),
        ("attempts", &attempts),
        ("action", &action),
    ];
    journal::log(captcha, "x7_captcha_log_failed", &values).await;
}

/// Kicks or bans the member, once told why. Gives what was done, as the journal says it.
pub async fn turn_away(captcha: &Captcha<'_>, user_id: &str, reason: &str) -> String {
    let (guild_id, lang) = (captcha.guild_id(), captcha.lang);
    let reason = said(lang, reason, &[]);
    let notice = said(lang, "x7_captcha_fail_notice", &[("reason", &reason)]);
    tell_refused(captcha.db(), guild_id, user_id, &notice, lang).await;
    let (done, key) = if captcha.settings.captcha_fail_action == "BAN" {
        let banned = sanctions::ban(guild_id, user_id, 0, &reason).await;
        (banned, "x7_captcha_word_banned")
    } else {
        let kicked = sanctions::kick(guild_id, user_id, &reason).await;
        (kicked, "x7_captcha_word_kicked")
    };
    if let Err(error) = done {
        tracing::warn!(%error, guild_id, user_id, "membre non exclu après son captcha");
    }
    said(lang, key, &[])
}

/// Once the session is over, or its message forgotten: else it would be posted again.
pub async fn remove_challenge(captcha: &Captcha<'_>, session: &Session) {
    let message_id = session.message_id.as_deref();
    let Some((channel_id, message_id)) = captcha.channel_id().zip(message_id) else {
        return;
    };
    if let Err(error) = messages::remove(channel_id, message_id, "").await {
        tracing::debug!(%error, channel_id, message_id, "captcha terminé non retiré");
    }
}

/// When the member could begin: a challenge turned into a picture began again with its end.
fn started_at(captcha: &Captcha<'_>, session: &Session) -> NaiveDateTime {
    // The end of who was sent back is put off: only the creation tells.
    if session.reverify {
        return session.created_at;
    }
    let given = session.expires_at - captcha.time_given();
    session.created_at.max(given)
}

/// `42 s`, or `3 min 05 s`.
fn written_time(taken: TimeDelta) -> String {
    let seconds = (taken.num_milliseconds().max(0) + 500) / 1000;
    match (seconds / 60, seconds % 60) {
        (0, seconds) => format!("{seconds} s"),
        (minutes, seconds) => format!("{minutes} min {seconds:02} s"),
    }
}
