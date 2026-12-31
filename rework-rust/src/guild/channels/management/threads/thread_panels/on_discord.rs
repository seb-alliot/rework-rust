//! What Discord is asked for the threads of the panels.
use runique::prelude::{serde_json::Value, *};

use super::applied::{PanelButton, Target};
use base_discord::{
    DiscordError, Refusal,
    requests::{
        api::{as_bot, change_or_why, read as answer_of, remove_or_why},
        checked_id,
    },
    server_content::server::{Channel, kind},
};

/// A thread as Discord tells it now.
#[derive(Deserialize)]
pub struct ThreadNow {
    #[serde(rename = "type")]
    kind: u8,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub rate_limit_per_user: Option<i64>,
    /// Those of a forum post.
    #[serde(default)]
    pub applied_tags: Vec<String>,
    #[serde(default)]
    thread_metadata: Option<State>,
}

#[derive(Deserialize)]
struct State {
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    locked: bool,
}

impl ThreadNow {
    pub fn is_archived(&self) -> bool {
        self.thread_metadata
            .as_ref()
            .is_some_and(|now| now.archived)
    }

    pub fn is_locked(&self) -> bool {
        self.thread_metadata.as_ref().is_some_and(|now| now.locked)
    }
}

fn path_of(thread_id: &str) -> Result<String, DiscordError> {
    Ok(format!("/channels/{}", checked_id(thread_id)?))
}

/// `None` when the thread is gone, or hidden from the bot.
pub async fn read(thread_id: &str) -> Result<Option<ThreadNow>, DiscordError> {
    match as_bot::<ThreadNow>(&path_of(thread_id)?).await {
        Ok(thread) => {
            let threads = [
                kind::ANNOUNCEMENT_THREAD,
                kind::PUBLIC_THREAD,
                kind::PRIVATE_THREAD,
            ];
            Ok(Some(thread).filter(|thread| threads.contains(&thread.kind)))
        }
        Err(DiscordError::Refused(403 | 404)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The threads of the server that aren't archived.
pub(super) async fn going_on(guild_id: &str) -> Result<HashSet<String>, DiscordError> {
    #[derive(Deserialize)]
    struct Active {
        threads: Vec<Thread>,
    }
    #[derive(Deserialize)]
    struct Thread {
        id: String,
    }

    let path = format!("/guilds/{}/threads/active", checked_id(guild_id)?);
    let active: Active = as_bot(&path).await?;
    Ok(active.threads.into_iter().map(|thread| thread.id).collect())
}

/// A thread, or a forum post, to open for a button.
pub struct Opening<'a> {
    pub button: &'a PanelButton,
    pub name: &'a str,
    /// Of a forum post.
    pub tags: &'a [&'a str],
    /// What a forum post starts with, as Discord takes it. A thread is opened empty.
    pub message: Option<Value>,
}

/// Opens it in `parent`; gives its identifier.
pub async fn open(parent: &Channel, opening: Opening<'_>, reason: &str) -> Result<String, Refusal> {
    #[derive(Serialize)]
    struct Sent<'a> {
        name: &'a str,
        auto_archive_duration: u32,
        rate_limit_per_user: u32,
        #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
        kind: Option<u8>,
        #[serde(skip_serializing_if = "Option::is_none")]
        invitable: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        applied_tags: Option<&'a [&'a str]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<Value>,
    }
    #[derive(Deserialize)]
    struct Opened {
        id: String,
    }

    let button = opening.button;
    let kind = match button.target {
        Target::Forum => None,
        Target::Private => Some(kind::PRIVATE_THREAD),
        Target::Public if parent.kind == kind::ANNOUNCEMENT => Some(kind::ANNOUNCEMENT_THREAD),
        Target::Public => Some(kind::PUBLIC_THREAD),
    };
    let sent = Sent {
        name: opening.name,
        auto_archive_duration: button.archive_minutes,
        rate_limit_per_user: button.slowmode_seconds,
        kind,
        // Its owner adds the others through the bot, which knows who is banned.
        invitable: (button.target == Target::Private).then_some(false),
        applied_tags: (button.target == Target::Forum).then_some(opening.tags),
        message: opening.message,
    };
    let path = format!("{}/threads", path_of(&parent.id)?);
    let answer = change_or_why(Method::POST, &path, &sent, reason).await?;
    Ok(answer_of::<Opened>(answer).await?.id)
}

/// What becomes of a thread; what isn't said stays.
#[derive(Default, Serialize)]
pub struct Change<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<&'a str>,
    #[serde(rename = "archived", skip_serializing_if = "Option::is_none")]
    pub is_archived: Option<bool>,
    #[serde(rename = "locked", skip_serializing_if = "Option::is_none")]
    pub is_locked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_per_user: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied_tags: Option<Vec<&'a str>>,
}

pub async fn change(thread_id: &str, change: &Change<'_>, reason: &str) -> Result<(), Refusal> {
    change_or_why(Method::PATCH, &path_of(thread_id)?, change, reason).await?;
    Ok(())
}

fn member_path(thread_id: &str, member_id: &str) -> Result<String, DiscordError> {
    let member_id = checked_id(member_id)?;
    Ok(format!(
        "{}/thread-members/{member_id}",
        path_of(thread_id)?
    ))
}

pub async fn has_member(thread_id: &str, member_id: &str) -> Result<bool, DiscordError> {
    match as_bot::<Value>(&member_path(thread_id, member_id)?).await {
        Ok(_) => Ok(true),
        Err(DiscordError::Refused(404)) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Takes a member out of the thread; one who isn't in it is no failure.
pub async fn remove_member(thread_id: &str, member_id: &str) -> Result<(), Refusal> {
    match remove_or_why(&member_path(thread_id, member_id)?, "").await {
        Err(refusal) if matches!(refusal.error, DiscordError::Refused(404)) => Ok(()),
        done => done,
    }
}
