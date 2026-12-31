//! The turn of a member: the channel opens to them alone, the bot says their code, and they
//! go before the next one is called.
// Bot: voiceCaptchaService.ts, `runTurn`, `awaitReplayRequest` and `speakCode`.
use runique::{
    prelude::*,
    tokio::{
        select,
        time::{Instant, sleep, timeout_at},
    },
};

use super::{
    BETWEEN_MEMBERS, LONGEST_GAP, SHORTEST_GAP, TO_ASK_AGAIN, TO_END, TO_ENTER, TO_SETTLE,
    as_picture, clips::Voice, line, notices, room, to_hear,
};
use crate::captcha::{Captcha, chance, sessions};
use base_discord::server_content::server;
use discord_shared::voices::{
    voice,
    voice_connection::{Connection, NoVoice},
};
use entities_protection::captcha_session::{ActiveModel, Column, Entity, Model as Session};

/// How many times the code is said again without going back to the line.
const MOST_AGAIN: usize = 2;
const LOOKS_EVERY: Duration = Duration::from_millis(400);

/// The first of the line. They are out of it afterwards, whatever happened.
pub async fn take(captcha: &Captcha<'_>, bot: &mut Connection, channel_id: &str, user_id: &str) {
    let guild_id = captcha.guild_id();
    let Some((session, sounds)) = about_to_hear(captcha, user_id).await else {
        line::leave(guild_id, user_id);
        return;
    };
    line::begin_turn(guild_id, user_id);
    if let Err(error) = room::open_to(captcha, channel_id, user_id).await {
        tracing::error!(%error, guild_id, user_id, "salon du captcha vocal non ouvert");
        as_picture::show_to(captcha, user_id).await;
        line::end_turn(guild_id, user_id);
        return;
    }
    let lost = bot.lost();
    let is_there = select! {
        is_there = called_in(captcha, channel_id, user_id) => Ok(is_there),
        () = lost => Err(NoVoice::Because("sorti du salon vocal")),
    };
    let heard = match is_there {
        Ok(true) => {
            start_clock(captcha, &session).await;
            speak(captcha, bot, channel_id, user_id, &sounds).await
        }
        Ok(false) => {
            notices::tell_missed(captcha, user_id).await;
            Ok(())
        }
        Err(error) => Err(error),
    };
    if let Err(error) = heard {
        tracing::warn!(%error, guild_id, user_id, "code du captcha vocal non énoncé");
        as_picture::show_to(captcha, user_id).await;
    }
    line::end_turn(guild_id, user_id);
    // At once: they would hear the code of the next one.
    if is_in(guild_id, channel_id, user_id) {
        const LABEL: &str = "Kotbo (captcha vocal — code énoncé)";
        room::put_out(captcha, user_id, "x9_vcaptcha_reason_code_spoken", LABEL).await;
    }
    room::close_to(captcha, channel_id, user_id, "x9_vcaptcha_reason_turn_end").await;
    sleep(BETWEEN_MEMBERS).await;
}

/// The challenge of the member as it is now, with what says its code: `None` for who left,
/// answered meanwhile, or has the picture.
async fn about_to_hear(
    captcha: &Captcha<'_>,
    user_id: &str,
) -> Option<(Session, Vec<&'static [u8]>)> {
    let guild_id = captcha.guild_id();
    match server::ask_member(guild_id, user_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return None,
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "membre du captcha vocal non trouvé");
            return None;
        }
    }
    let session = match to_hear(captcha, user_id).await {
        Ok(session) => session?,
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "captcha vocal non lu");
            return None;
        }
    };
    let sounds = Voice::of(captcha.settings).saying(&session.code);
    if sounds.is_none() {
        // Said without one of its symbols, it could never be answered.
        tracing::info!(
            guild_id,
            user_id,
            "code impossible à énoncer, image envoyée"
        );
        as_picture::show_to(captcha, user_id).await;
    }
    Some((session, sounds?))
}

/// Calls the member, and waits for them. `false` when they didn't come.
async fn called_in(captcha: &Captcha<'_>, channel_id: &str, user_id: &str) -> bool {
    let guild_id = captcha.guild_id();
    let until = Instant::now() + TO_ENTER;
    notices::call_in(captcha, channel_id, user_id).await;
    let entered = async {
        while !is_in(guild_id, channel_id, user_id) {
            sleep(Duration::from_millis(100)).await;
        }
    };
    timeout_at(until, entered).await.is_ok()
}

fn is_in(guild_id: &str, channel_id: &str, user_id: &str) -> bool {
    voice::place_of(guild_id, user_id).is_some_and(|place| place == channel_id)
}

/// The time to answer starts here: the wait in the line isn't theirs.
async fn start_clock(captcha: &Captcha<'_>, session: &Session) {
    if !session.awaiting_turn {
        return;
    }
    let started = ActiveModel {
        awaiting_turn: Set(false),
        expires_at: Set(captcha.ends_at()),
        ..<ActiveModel as Default>::default()
    };
    let written = Entity::update_many()
        .set(started)
        .filter(Column::Id.eq(session.id.as_str()))
        .filter(Column::Status.eq(sessions::PENDING))
        .exec(captcha.db())
        .await;
    if let Err(error) = written {
        let (guild_id, user_id) = (captcha.guild_id(), session.user_id.as_str());
        tracing::error!(%error, guild_id, user_id, "chrono du captcha vocal non lancé");
    }
}

/// Says the code, and again if the member asks for it.
async fn speak(
    captcha: &Captcha<'_>,
    bot: &mut Connection,
    channel_id: &str,
    user_id: &str,
    sounds: &[&'static [u8]],
) -> Result<(), NoVoice> {
    let guild_id = captcha.guild_id();
    sleep(TO_SETTLE).await;
    for times in 0..=MOST_AGAIN {
        let can_ask_again = times < MOST_AGAIN;
        // Before it is said the last time: who asks then goes back to the line.
        line::let_ask_again(guild_id, can_ask_again);
        for sound in sounds {
            bot.play(sound).await?;
            sleep(gap()).await;
        }
        sleep(TO_END).await;
        if !can_ask_again || !is_asked_again(guild_id, channel_id, user_id).await {
            break;
        }
    }
    Ok(())
}

fn gap() -> Duration {
    let more = chance::below(LONGEST_GAP - SHORTEST_GAP).unwrap_or_default();
    Duration::from_millis(u64::from(SHORTEST_GAP + more))
}

/// Waits for the member to ask, as long as they stay and nobody comes behind them.
async fn is_asked_again(guild_id: &str, channel_id: &str, user_id: &str) -> bool {
    let until = Instant::now() + TO_ASK_AGAIN;
    while Instant::now() < until {
        if line::take_request(guild_id) {
            return true;
        }
        // Themselves included.
        if !is_in(guild_id, channel_id, user_id) || line::length(guild_id) > 1 {
            return false;
        }
        sleep(LOOKS_EVERY).await;
    }
    false
}
