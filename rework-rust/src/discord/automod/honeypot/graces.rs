//! The delay to say that it was a mistake. In memory for what is asked at every message,
//! in Redis for what must be settled once: whoever removes it there decides.
use std::sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicU32, Ordering},
};

use runique::prelude::{AEngine, Duration, HashMap, LazyLock, Utc, tokio, tracing};
use runique::translation::Lang;

use super::{
    MISTAKE,
    caught::Caught,
    kept_graces::{self, Grace},
    remove, sanction,
    settings::Settings,
};
use crate::{AUTOMOD, turns::wait_for_turn};
use base_discord::{
    DiscordError,
    requests::messages::{
        Mentions, Message,
        components::{Button, Component, Style},
        post_or_why,
    },
};
use discord_shared::{failures::Failed, owner, servers};
use guild_core::language;
use guild_moderation::bot_texts::said;

/// Past it, the TypeScript bot had the module in between: nobody is sanctioned that late.
const TOO_LATE: i64 = 3_600_000;

struct Waiting {
    channel_id: String,
    /// As [`leveled`] gives it.
    text: String,
    due_at: i64,
}

/// By server and member.
static WAITING: LazyLock<Mutex<HashMap<String, Waiting>>> = LazyLock::new(Mutex::default);

/// How many times the module had been taken over when the delays were last taken up.
static TAKEN_UP: AtomicU32 = AtomicU32::new(0);

fn waiting() -> MutexGuard<'static, HashMap<String, Waiting>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn remember(key: &str, grace: &Grace) {
    let known = Waiting {
        channel_id: grace.caught.channel_id.clone(),
        text: leveled(&grace.caught.content),
        due_at: grace.due_at,
    };
    waiting().insert(key.to_string(), known);
}

/// Whether the member had a delay under way, which ends here for this process.
pub fn forget(key: &str) -> bool {
    waiting().remove(key).is_some()
}

pub fn is_waiting(key: &str) -> bool {
    waiting().contains_key(key)
}

fn is_due_at(key: &str, due_at: i64) -> bool {
    let waiting = waiting();
    waiting.get(key).is_some_and(|known| known.due_at == due_at)
}

/// Whether the member sends in another channel what they wrote in the trap.
pub fn is_repeated_elsewhere(key: &str, channel_id: &str, content: &str) -> bool {
    let waiting = waiting();
    waiting.get(key).is_some_and(|known| {
        known.channel_id != channel_id && !known.text.is_empty() && known.text == leveled(content)
    })
}

/// The text without what a copy may change: its case, its spaces.
fn leveled(content: &str) -> String {
    let words: Vec<&str> = content.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

fn in_a_while(seconds: i64) -> i64 {
    Utc::now().timestamp_millis() + seconds * 1000
}

/// Removes the message and gives its author `seconds` to say that it was a mistake.
pub async fn begin(
    engine: &AEngine,
    caught: Caught,
    message_id: &str,
    seconds: i32,
) -> Result<(), Failed> {
    let key = caught.key();
    remove(&caught.channel_id, message_id).await;
    let turn = wait_for_turn(key.clone()).await;
    let seconds = i64::from(seconds);
    let mut grace = Grace {
        caught,
        notice_id: None,
        seconds,
        due_at: in_a_while(seconds),
    };
    if !kept_graces::add(engine, &key, &grace).await? {
        // Their two messages came together.
        drop(turn);
        return end_by_sanction(engine, &key, None).await;
    }
    remember(&key, &grace);
    let announced = announce(engine, &mut grace).await;
    grace.due_at = in_a_while(seconds);
    let begun = match announced {
        Ok(()) => kept_graces::change(engine, &key, &grace).await,
        Err(failure) => Err(failure),
    };
    if let Err(failure) = begun {
        // They can't be told of the delay, or it can't be followed: they are let go.
        forget(&key);
        remove_notice(&grace).await;
        kept_graces::remove(engine, &key).await?;
        return Err(failure);
    }
    remember(&key, &grace);
    end_on_time(engine.clone(), key, &grace);
    Ok(())
}

/// Posts the message with the button. Where the bot may not write, the delay runs without
/// it; Discord out of reach is a failure.
async fn announce(engine: &AEngine, grace: &mut Grace) -> Result<(), Failed> {
    let Caught {
        guild_id,
        user_id,
        channel_id,
        ..
    } = &grace.caught;
    let lang = language::spoken_on(&engine.db, guild_id).await;
    let label = said(lang, "x1_honeypot_mistake_btn", &[]);
    let button = Button::new(Style::Secondary, format!("{MISTAKE}{user_id}"), label);
    let notice = Message::text(notice_text(lang, user_id, grace.seconds))
        .with_components(vec![Component::buttons(vec![button])])
        .notifying(Mentions::of_member(user_id));
    match post_or_why(channel_id, &notice).await {
        Ok(notice_id) => grace.notice_id = Some(notice_id),
        Err(refusal) if matches!(refusal.error, DiscordError::Refused(_)) => {
            tracing::warn!(%refusal, guild_id, "avertissement du salon piège non posté");
        }
        Err(refusal) => return Err(refusal.into()),
    }
    Ok(())
}

fn notice_text(lang: Lang, user_id: &str, seconds: i64) -> String {
    let delay = if seconds >= 60 {
        let minutes = (seconds as f64 / 60.0).to_string();
        let plural = if seconds >= 120 { "s" } else { "" };
        let values = [("n", minutes.as_str()), ("plural", plural)];
        said(lang, "x1_honeypot_grace_min", &values)
    } else {
        said(
            lang,
            "x1_honeypot_grace_sec",
            &[("n", &seconds.to_string())],
        )
    };
    let values = [("id", user_id), ("delay", delay.as_str())];
    said(lang, "x1_honeypot_grace_notice", &values)
}

fn end_on_time(engine: AEngine, key: String, grace: &Grace) {
    let due_at = grace.due_at;
    let delay = Duration::from_secs(grace.seconds.unsigned_abs());
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        // Given back meanwhile, the module is the TypeScript bot's.
        if !owner::has(AUTOMOD) || !is_due_at(&key, due_at) {
            return;
        }
        if let Err(failure) = end_by_sanction(&engine, &key, Some(due_at)).await {
            tracing::error!(%failure, key, "membre du salon piège non sanctionné");
        }
    });
}

/// Ends the delay of the member, the one due at `due_at` if it is said; `None` when it was
/// settled already.
pub async fn take(
    engine: &AEngine,
    key: &str,
    due_at: Option<i64>,
) -> Result<Option<Grace>, Failed> {
    let _turn = wait_for_turn(key.to_string()).await;
    let Some(grace) = kept_graces::read(engine, key).await? else {
        forget(key);
        return Ok(None);
    };
    if due_at.is_some_and(|due_at| due_at != grace.due_at) {
        return Ok(None);
    }
    forget(key);
    let is_ours = kept_graces::remove(engine, key).await?;
    Ok(is_ours.then_some(grace))
}

/// Ends the delay by the sanction, unless the server gave its trap up meanwhile.
pub async fn end_by_sanction(
    engine: &AEngine,
    key: &str,
    due_at: Option<i64>,
) -> Result<(), Failed> {
    let Some(grace) = take(engine, key, due_at).await? else {
        return Ok(());
    };
    remove_notice(&grace).await;
    let caught = &grace.caught;
    let (guild_id, channel_id) = (caught.guild_id.as_str(), caught.channel_id.as_str());
    if !servers::runs(engine, guild_id, AUTOMOD).await? {
        return Ok(());
    }
    match Settings::of_trap(&engine.db, guild_id, channel_id).await? {
        Some(settings) => sanction::punish(engine, caught, None, &settings).await,
        None => Ok(()),
    }
}

async fn remove_notice(grace: &Grace) {
    if let Some(notice_id) = &grace.notice_id {
        remove(&grace.caught.channel_id, notice_id).await;
    }
}

/// Takes up the delays a bot stopped meanwhile left, once each time it has the module.
pub async fn take_up(engine: &AEngine) -> Result<(), Failed> {
    let times_taken = owner::times_taken(AUTOMOD);
    if TAKEN_UP.swap(times_taken, Ordering::Relaxed) == times_taken {
        return Ok(());
    }
    let taken_up = async {
        for (key, grace) in kept_graces::all(engine).await? {
            take_up_one(engine, key, grace).await?;
        }
        Ok::<_, Failed>(())
    };
    let taken_up = taken_up.await;
    if taken_up.is_err() {
        TAKEN_UP.store(0, Ordering::Relaxed);
    }
    taken_up
}

/// The whole delay again: nobody answered the button while the bot was away.
async fn take_up_one(engine: &AEngine, key: String, mut grace: Grace) -> Result<(), Failed> {
    if !servers::is_served_here(&grace.caught.guild_id) {
        return Ok(());
    }
    let _turn = wait_for_turn(key.clone()).await;
    let now = Utc::now().timestamp_millis();
    if grace.due_at > now && is_due_at(&key, grace.due_at) {
        return Ok(());
    }
    // Settled since the list was read.
    let kept = kept_graces::read(engine, &key).await?;
    if kept.is_none_or(|kept| kept.due_at != grace.due_at) {
        return Ok(());
    }
    if now - grace.due_at > TOO_LATE {
        forget(&key);
        kept_graces::remove(engine, &key).await?;
        remove_notice(&grace).await;
        return Ok(());
    }
    grace.due_at = in_a_while(grace.seconds);
    kept_graces::change(engine, &key, &grace).await?;
    remember(&key, &grace);
    end_on_time(engine.clone(), key, &grace);
    Ok(())
}
