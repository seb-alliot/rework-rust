//! The questions asked that wait for their answer, in memory only: which message each one is,
//! and who it asks.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::{
    prelude::{AEngine, BoxFuture, Duration, LazyLock, tokio},
    tokio::sync::oneshot,
};
use twilight_model::gateway::payload::incoming::MessageCreate;

use base_discord::requests::messages::Message;
use discord_shared::{calls::ComponentCall, failures::Failed};

const LONGEST_WAIT: Duration = Duration::from_secs(300);

pub struct Waiting {
    pub message_id: String,
    pub channel_id: String,
    pub user_id: String,
    pub awaited: Awaited,
}

pub enum Awaited {
    Choice {
        label: String,
        choices: Vec<String>,
        chosen: oneshot::Sender<String>,
    },
    File(oneshot::Sender<File>),
}

pub struct File {
    pub name: String,
    pub url: String,
}

static WAITING: LazyLock<Mutex<Vec<Waiting>>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, Vec<Waiting>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Takes out the first question that is so: it has its answer, or waits no more.
fn take(is_it: impl Fn(&Waiting) -> bool) -> Option<Waiting> {
    let mut waiting = waiting();
    let place = waiting.iter().position(is_it)?;
    Some(waiting.remove(place))
}

/// Waits for what `answer` receives, `None` once the member took too long.
pub async fn answer_to<T>(asked: Waiting, mut answer: oneshot::Receiver<T>) -> Option<T> {
    let message_id = asked.message_id.clone();
    waiting().push(asked);
    if let Ok(answered) = tokio::time::timeout(LONGEST_WAIT, &mut answer).await {
        return answered.ok();
    }
    if take(|one| one.message_id == message_id).is_some() {
        return None;
    }
    // Answered at that very moment.
    answer.await.ok()
}

fn waits_for_file(one: &Waiting, channel_id: &str, user_id: &str) -> bool {
    matches!(one.awaited, Awaited::File(_))
        && one.channel_id == channel_id
        && one.user_id == user_id
}

/// Gives the file of the message to the question that waits for it; `false` when none does. The
/// message is one of the ticket all the same.
pub fn take_answer<'a>(_engine: &'a AEngine, message: &'a MessageCreate) -> BoxFuture<'a, bool> {
    Box::pin(async move {
        let Some(file) = message.attachments.first() else {
            return false;
        };
        let channel_id = message.channel_id.to_string();
        let user_id = message.author.id.to_string();
        let asked = take(|one| waits_for_file(one, &channel_id, &user_id));
        let Some(Awaited::File(sent)) = asked.map(|asked| asked.awaited) else {
            return false;
        };
        let file = File {
            name: file.filename.clone(),
            url: file.url.clone(),
        };
        sent.send(file).is_ok()
    })
}

/// A choice in the menu of a question, or one of its buttons. From another member, or once
/// nothing waits any more, it changes nothing.
pub async fn chosen(call: &ComponentCall) -> Result<(), Failed> {
    let message_id = call.message.as_ref().map(|message| message.id.to_string());
    let asked =
        take(|one| Some(&one.message_id) == message_id.as_ref() && one.user_id == call.user_id);
    let Some(Awaited::Choice {
        label,
        choices,
        chosen,
    }) = asked.map(|asked| asked.awaited)
    else {
        return call.update_later().await;
    };
    // Both end with the rank of the choice.
    let picked = call.values.first().unwrap_or(&call.custom_id);
    let rank = picked.rsplit(':').next().and_then(|rank| rank.parse().ok());
    let answer = rank.and_then(|rank: usize| choices.into_iter().nth(rank));
    let answer = answer.unwrap_or_default();
    let told = Message::text(format!("✅ **{label}** : **{answer}**"));
    // Nobody listens any more once the bot stops: the member still reads their choice.
    chosen.send(answer).ok();
    call.update(told.with_components(Vec::new())).await
}
