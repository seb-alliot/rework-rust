//! `/casier clear`, for the owner of the server: asked again before anything is erased.
// Bot: casier.ts, `executeClear`.
use std::sync::{Mutex, MutexGuard};

use runique::prelude::{ADb, Duration, HashMap, LazyLock, tokio, tracing};

use crate::{ink::Ink, stopped::Stopped};
use base_discord::{
    Refusal,
    requests::messages::{
        Message,
        components::{Button, Component, Style},
    },
    server_content::server,
};
use base_locks::LockAnyway;
use discord_shared::{
    checks::failures::Failed,
    screens::embeds,
    sending::calls::{CommandCall, ComponentCall, InteractionAddress},
};
use guild_moderation::{
    applied_sanctions::Person,
    given_sanctions::sanction_changes::{clear, count_clearable},
};

pub const BUTTONS: &str = "casier:clear:";
const CONFIRM: &str = "casier:clear:confirm";
const CANCEL: &str = "casier:clear:cancel";

const ANSWERS_FOR: Duration = Duration::from_secs(60);

/// What waits for the answer of the owner.
struct Waiting {
    guild_id: String,
    /// Everybody when `None`.
    user_id: Option<String>,
    asker_id: String,
}

/// By message. Restarted, the bot forgets them, as the TypeScript one.
static WAITING: LazyLock<Mutex<HashMap<String, Waiting>>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, HashMap<String, Waiting>> {
    WAITING.lock_anyway()
}

pub async fn ask(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let ink = Ink::of(call.lang).await;
    let known = server::server(guild_id).await.map_err(Refusal::from)?;
    let is_owner = (*known)
        .as_ref()
        .is_some_and(|server| server.belongs_to(&call.user_id));
    if !is_owner {
        return refuse(call, &ink, "mt_error_title", "b5_casier_clear_owner_only").await;
    }
    let target = call.member("member");
    let user_id = target.map(|target| target.user.id.to_string());
    let count = count_clearable(&call.engine.db, guild_id, user_id.as_deref()).await?;
    if count == 0 {
        let title = "b5_casier_clear_confirm_title";
        return refuse(call, &ink, title, "b5_casier_clear_nothing").await;
    }

    let count = count.to_string();
    let head = match &user_id {
        Some(user_id) => {
            let user = format!("<@{user_id}>");
            let values = [("count", count.as_str()), ("user", &user)];
            ink.say("b5_casier_clear_confirm_member", &values)
        }
        None => ink.say("b5_casier_clear_confirm_server", &[("count", &count)]),
    };
    let kept = ink.say("b5_casier_clear_kept", &[]);
    let title = ink.say("b5_casier_clear_confirm_title", &[]);
    let question = embeds::failure(call.lang, &title, format!("{head}\n\n{kept}")).await;
    let confirm = ink.say("b5_casier_clear_confirm_button", &[]);
    let cancel = ink.say("b5_casier_clear_cancel_button", &[]);
    let buttons = Component::buttons(vec![
        Button::new(Style::Danger, CONFIRM, confirm),
        Button::new(Style::Secondary, CANCEL, cancel),
    ]);
    let question = Message::embed(question).with_components(vec![buttons]);
    let message_id = call.edit_answer_and_locate(&question).await?;
    let asked = Waiting {
        guild_id: guild_id.to_string(),
        user_id,
        asker_id: call.user_id.clone(),
    };
    waiting().insert(message_id.clone(), asked);
    tokio::spawn(give_up(call.address().clone(), message_id, cancelled(&ink)));
    Ok(())
}

async fn refuse(call: &CommandCall, ink: &Ink, title: &str, why: &str) -> Result<(), Failed> {
    let (title, why) = (ink.say(title, &[]), ink.say(why, &[]));
    let refusal = embeds::failure(call.lang, &title, why).await;
    call.edit_answer(&Message::embed(refusal)).await
}

/// Over containers, Discord takes no plain text.
fn cancelled(ink: &Ink) -> Message {
    let text = ink.say("b5_casier_clear_cancelled", &[]);
    Message::components(vec![Component::text(text)])
}

async fn give_up(address: InteractionAddress, message_id: String, cancelled: Message) {
    tokio::time::sleep(ANSWERS_FOR).await;
    if waiting().remove(&message_id).is_none() {
        return;
    }
    // The message may be gone.
    if let Err(error) = address.edit_answer(&cancelled).await {
        tracing::debug!(error = %error.in_full(), "vidage du casier non refermé");
    }
}

pub async fn use_button(call: &ComponentCall) -> Result<(), Failed> {
    let message_id = call.message.as_ref().map(|message| message.id.to_string());
    let asked = message_id.and_then(|id| {
        let mut waiting = waiting();
        let is_theirs = waiting.get(&id)?.asker_id == call.user_id;
        is_theirs.then(|| waiting.remove(&id))?
    });
    let Some(asked) = asked else {
        return Ok(());
    };
    let ink = Ink::of(call.lang).await;
    if call.custom_id != CONFIRM {
        return call.update(cancelled(&ink)).await;
    }
    call.update_later().await?;
    let done = clear_now(&call.engine.db, &asked, call.user_tag()).await;
    let embed = match done {
        Ok(count) => {
            let title = ink.say("b5_casier_clear_done_title", &[]);
            let done = ink.say("b5_casier_clear_done", &[("count", &count.to_string())]);
            embeds::success(call.lang, &title, done).await
        }
        Err(stopped) => {
            let why = "b5_casier_load_error";
            stopped.shown(call.lang, "mt_error_title", why).await
        }
    };
    call.edit_answer(&Message::embed(embed).with_components(Vec::new()))
        .await
}

async fn clear_now(db: &ADb, asked: &Waiting, tag: String) -> Result<u64, Stopped> {
    let by = Person::new(asked.asker_id.as_str(), tag);
    let count = clear(db, &asked.guild_id, asked.user_id.as_deref(), &by).await?;
    tracing::info!(
        guild_id = asked.guild_id,
        by = by.id,
        count,
        "casier vidé depuis Discord"
    );
    Ok(count)
}
