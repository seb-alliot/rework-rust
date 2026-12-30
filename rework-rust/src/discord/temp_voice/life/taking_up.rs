//! The channels a server had before the bot started, found again.
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::prelude::{AEngine, Duration, HashMap, LazyLock, tracing};

use base_discord::server_content::server::{self, kind};
use discord_shared::{failures::Failed, language::said, owner, voice};
use guild_temp_voice::{
    open::{self, TempChannel},
    settings::ModuleSettings,
};

use super::{
    closing::{self, Gone},
    of_discord,
};
use crate::{
    AUTO_THREAD,
    around::Around,
    ownership, turns,
    writing::{category, presence},
};

/// Every event of the server would try again otherwise, while Discord is out of reach.
const PAUSE_AFTER_FAILURE: Duration = Duration::from_secs(30);

enum State {
    /// Since the bot took the module over for this time.
    TakenUp {
        times_taken: u32,
    },
    FailedAt(Instant),
}

/// By server.
static STATES: LazyLock<Mutex<HashMap<String, State>>> = LazyLock::new(Mutex::default);

fn states() -> MutexGuard<'static, HashMap<String, State>> {
    STATES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `None` when it is to be tried.
fn known(guild_id: &str) -> Option<bool> {
    match states().get(guild_id)? {
        State::TakenUp { times_taken } => {
            let is_current = *times_taken == owner::times_taken(AUTO_THREAD);
            is_current.then_some(true)
        }
        State::FailedAt(at) => (at.elapsed() < PAUSE_AFTER_FAILURE).then_some(false),
    }
}

/// Whether what is remembered of the channels can be relied on: not when the TypeScript
/// bot had them since.
pub fn is_done(guild_id: &str) -> bool {
    known(guild_id) == Some(true)
}

pub fn forget(guild_id: &str) {
    states().remove(guild_id);
}

/// Finds the channels of the server again unless it is done; whether they are known. To
/// ask before anything is decided about one of them.
pub async fn make_sure(engine: &AEngine, guild_id: &str) -> bool {
    if let Some(is_known) = known(guild_id) {
        return is_known;
    }
    // No failure to wait after: it is known in a moment.
    if !voice::is_known(guild_id) {
        return false;
    }
    let _turn = turns::wait_for_server(guild_id).await;
    match known(guild_id) {
        Some(is_known) => is_known,
        None => try_to_take_up(engine, guild_id, false).await,
    }
}

/// The same when Discord describes the server anew: what happened meanwhile was missed.
pub async fn again(engine: &AEngine, guild_id: &str) {
    let _turn = turns::wait_for_server(guild_id).await;
    let was_known = is_done(guild_id);
    try_to_take_up(engine, guild_id, was_known).await;
}

async fn try_to_take_up(engine: &AEngine, guild_id: &str, was_known: bool) -> bool {
    let times_taken = owner::times_taken(AUTO_THREAD);
    let is_done = take_up(engine, guild_id, was_known).await;
    let is_done = is_done.unwrap_or_else(|failure| {
        tracing::error!(guild_id, %failure, "vocaux temporaires non repris");
        false
    });
    // What was known before a failure still is.
    if is_done || !was_known {
        let state = if is_done {
            State::TakenUp { times_taken }
        } else {
            State::FailedAt(Instant::now())
        };
        states().insert(guild_id.to_string(), state);
    }
    is_done
}

/// `false` when nothing can be said of the server: its channels are only gone when Discord
/// lists the others, and only empty when it said who is where.
async fn take_up(engine: &AEngine, guild_id: &str, was_known: bool) -> Result<bool, Failed> {
    if !voice::is_known(guild_id) {
        return Ok(false);
    }
    let saved = open::of_servers(&engine.db, vec![guild_id.to_string()]).await?;
    if !was_known {
        forget_closed(guild_id, &saved);
    }
    if saved.is_empty() {
        return Ok(true);
    }
    // Not a kept answer: a channel made since would be taken for gone.
    let listed = server::ask_server(guild_id).await.map_err(of_discord)?;
    let around = Around::read(engine, guild_id).await.map_err(of_discord)?;
    let (Some(listed), Some(around)) = (listed, around) else {
        return Ok(false);
    };
    let settings = ModuleSettings::read(&engine.db, guild_id).await;
    let removes_empty = settings.ownership.removes_empty;

    let (mut kept, mut removed) = (0_u32, 0_u32);
    for (channel_id, mut open) in saved {
        let _turn = turns::wait_for_channel(&channel_id).await;
        // Closed while the server was read.
        if was_known && !open::is_open(&channel_id) {
            continue;
        }
        if !was_known {
            keep_unsaved(&channel_id, &mut open);
            closing::forget_panels(&channel_id);
            open::forget(&channel_id);
        }
        let channel = listed.channel(&channel_id);
        let is_there = channel.is_some_and(|channel| channel.kind == kind::VOICE);
        if !is_there {
            ownership::channel_is_gone(engine, guild_id, &channel_id, None);
            closing::forget(engine, &channel_id).await;
            let gone = Gone {
                channel_id: &channel_id,
                category_id: None,
                owner_id: Some(&open.owner_id),
            };
            let why = said(around.lang, "log_tempvoice_delete_gone");
            closing::note(&around, gone, why).await;
            removed += 1;
        } else if find_again(&around, &channel_id, open, removes_empty).await {
            kept += 1;
        } else {
            removed += 1;
        }
    }
    tracing::info!(guild_id, kept, removed, "vocaux temporaires repris");
    category::realign_server(&around).await;
    Ok(true)
}

/// Those the TypeScript bot closed when it had the module.
fn forget_closed(guild_id: &str, saved: &[(String, TempChannel)]) {
    for channel_id in open::ids_of(guild_id) {
        if !saved.iter().any(|(id, _)| *id == channel_id) {
            open::forget(&channel_id);
            closing::forget_panels(&channel_id);
        }
    }
}

/// What this bot remembered of the channel and the table doesn't hold, unless it has
/// another owner since.
fn keep_unsaved(channel_id: &str, saved: &mut TempChannel) {
    let former = open::read(channel_id).filter(|former| former.owner_id == saved.owner_id);
    if let Some(former) = former {
        saved.is_reserved_for_members = former.is_reserved_for_members;
        saved.panel_id = former.panel_id;
        saved.owner_left_at = former.owner_left_at;
        saved.origins = former.origins;
    }
}

/// Keeps a channel that is still there, or closes it when it is empty; whether it stays.
async fn find_again(
    around: &Around,
    channel_id: &str,
    open: TempChannel,
    removes_empty: bool,
) -> bool {
    // Known first: one that Discord refuses to remove can still be used.
    if !open::is_open(channel_id) {
        open::keep(channel_id, open);
    }
    let present = voice::present_in(&around.guild_id, channel_id);
    if !voice::is_known(&around.guild_id) {
        return true;
    }
    if present.is_empty() && removes_empty {
        let why = said(around.lang, "panel_tempvoice_audit_empty_startup");
        if closing::close(around, channel_id, why).await {
            return false;
        }
    }
    if let Err(error) = presence::put_right(around, channel_id, &present).await {
        tracing::warn!(%error, channel_id, "écriture des membres en vocal non réparée");
    }
    true
}
