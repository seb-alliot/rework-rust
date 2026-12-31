//! What is written in the channel of the captcha: nothing stays there, and the code of the
//! picture is read.
// Bot: captchaService.ts, `handleCaptchaMessage`.
use runique::prelude::*;
use twilight_model::gateway::payload::incoming::MessageCreate;

use super::{
    Captcha,
    decision::is_in_force,
    outcome::{self, Mistake},
    say_for, sessions,
};
use base_discord::{
    requests::messages::{self, Mentions, Message},
    server_content::server::Member,
};
use discord_automod::message_filters::posted::author_of;
use discord_shared::{checks::failures::Failed, turns::wait_for_turn};
use entities_protection::{
    captcha_session::Model as Session, raid_protection_config::Model as Settings,
};
use guild_moderation::bot_texts::said;

const WRONG_STAYS: Duration = Duration::from_secs(8);
const PASSED_STAYS: Duration = Duration::from_secs(10);
/// Longer for who is let in without their role: they have to wait for the staff.
const HALF_PASSED_STAYS: Duration = Duration::from_secs(60);

/// Whether the captcha dealt with the message: no filter has to see it then.
pub async fn read(
    engine: &AEngine,
    settings: &Settings,
    message: &MessageCreate,
) -> Result<bool, Failed> {
    let captcha_channel = settings.captcha_channel_id.as_deref();
    let channel_id = message.channel_id.to_string();
    if captcha_channel != Some(channel_id.as_str()) {
        return Ok(false);
    }
    let guild_id = settings.guild_id.as_str();
    let user_id = message.author.id.to_string();
    // Two codes typed at once are two attempts.
    let _turn = wait_for_turn(sessions::turn_name(guild_id, &user_id)).await;
    let session = sessions::pending_of(&engine.db, guild_id, &user_id).await?;
    // A raid can start challenges where the captcha is off: they are answered all the same.
    if session.is_none() && !is_in_force(settings) {
        return Ok(false);
    }
    let message_id = message.id.to_string();
    if let Err(error) = messages::remove(&channel_id, &message_id, "").await {
        tracing::debug!(%error, channel_id, "message du salon du captcha non retiré");
    }
    // The keypad is played with its buttons: a code typed doesn't count.
    let Some(session) = session.filter(|session| session.mode != sessions::KEYPAD) else {
        return Ok(true);
    };
    let captcha = Captcha::of(engine, settings).await;
    if message.content.trim().to_uppercase() == session.code {
        accept(&captcha, &channel_id, &session, author_of(message).as_ref()).await?;
    } else {
        count_mistake(&captcha, &channel_id, session).await?;
    }
    Ok(true)
}

async fn accept(
    captcha: &Captcha<'_>,
    channel_id: &str,
    session: &Session,
    member: Option<&Member>,
) -> Result<(), Failed> {
    if !sessions::close(captcha.db(), session, sessions::VERIFIED).await? {
        return Ok(());
    }
    let (key, stays) = if outcome::passed(captcha, session, member).await {
        ("x7_captcha_success_notice", PASSED_STAYS)
    } else {
        ("x7_captcha_success_norole_notice", HALF_PASSED_STAYS)
    };
    let user = format!("<@{}>", session.user_id);
    let said = said(captcha.lang, key, &[("user", &user)]);
    say_for(channel_id, notice(said, session), stays).await;
    Ok(())
}

async fn count_mistake(
    captcha: &Captcha<'_>,
    channel_id: &str,
    session: Session,
) -> Result<(), Failed> {
    match outcome::count_mistake(captcha, session).await? {
        Mistake::Left(session, left) => {
            let (user, left) = (format!("<@{}>", session.user_id), left.to_string());
            let values = [("user", user.as_str()), ("remaining", &left)];
            let said = said(captcha.lang, "x7_captcha_wrong_code", &values);
            say_for(channel_id, notice(said, &session), WRONG_STAYS).await;
        }
        Mistake::Last(session) => outcome::failed(captcha, &session).await,
        Mistake::Overtaken => {}
    }
    Ok(())
}

fn notice(said: String, session: &Session) -> Message {
    Message::text(said).notifying(Mentions::of_member(&session.user_id))
}
