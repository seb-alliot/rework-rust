//! The signs a member gives without a button: ✅ under the message, or anything written in
//! the thread.
// Bot: convocationEvents.ts, and convocationService.ts for `handleConvocationReaction` and
// `handleConvocationThreadMessage`.
use runique::{prelude::*, tokio::sync::Mutex};
use twilight_model::{channel::message::EmojiReactionType, gateway::event::Event};

use super::{ACKNOWLEDGED, ANSWERED, PENDING, mark_answered, shown};
use crate::SANCTIONS;
use base_database::db::now;
use discord_shared::{failures::Failed, module::Heard, owner};
use entities_team::convocation::{ActiveModel, Column, Entity};
use guild_core::language;

/// How the threads begin; the name of the member follows.
pub const THREAD_NAME: &str = "Convocation •";

/// The threads where an answer is waited for, each with its member. Every message passes
/// by here: the database isn't asked about each.
#[derive(Default)]
struct Awaited {
    members: HashMap<String, String>,
    /// Which time the bot had the module when they were read: see [`owner::times_taken`].
    read_for: Option<u32>,
}

static AWAITED: LazyLock<Mutex<Awaited>> = LazyLock::new(Mutex::default);

impl Awaited {
    /// Reads them once, then again if the TypeScript bot had the module meanwhile.
    async fn read(&mut self, db: &ADb) -> Result<(), DbErr> {
        let taken = Some(owner::times_taken(SANCTIONS));
        if self.read_for == taken {
            return Ok(());
        }
        let members: Vec<(String, String)> = search!(Entity => Status eq PENDING)
            .into_select()
            .select_only()
            .columns([Column::ThreadId, Column::UserId])
            .filter(Column::ThreadId.is_not_null())
            .into_tuple()
            .all(db)
            .await?;
        self.members = members.into_iter().collect();
        self.read_for = taken;
        Ok(())
    }
}

/// A convocation just sent: what its member writes in the thread answers it.
pub async fn wait_for_answer(db: &ADb, thread_id: &str, user_id: &str) {
    let mut awaited = AWAITED.lock().await;
    if let Err(error) = awaited.read(db).await {
        // The next message has them read, this one with the others.
        tracing::warn!(%error, thread_id, "convocations en attente non lues");
        return;
    }
    let (thread_id, user_id) = (thread_id.to_string(), user_id.to_string());
    awaited.members.insert(thread_id, user_id);
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let Event::MessageCreate(message) = &heard.event else {
        return Ok(());
    };
    if message.author.bot || message.guild_id.is_none() {
        return Ok(());
    }
    let db = &heard.engine.db;
    let thread_id = message.channel_id.to_string();
    {
        let mut awaited = AWAITED.lock().await;
        awaited.read(db).await?;
        let member = awaited.members.get(&thread_id);
        if member.is_none_or(|member| *member != message.author.id.to_string()) {
            return Ok(());
        }
    }
    let summoned = search!(Entity => ThreadId eq thread_id.as_str())
        .first(db)
        .await?;
    if let Some(summoned) = summoned {
        mark_answered(db, &summoned.id).await?;
    }
    AWAITED.lock().await.members.remove(&thread_id);
    Ok(())
}

pub async fn on_reaction(heard: &Heard) -> Result<(), Failed> {
    let (Event::ReactionAdd(added), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let is_acknowledgement =
        matches!(&added.emoji, EmojiReactionType::Unicode { name } if name == ACKNOWLEDGED);
    if !is_acknowledgement || added.member.as_ref().is_some_and(|member| member.user.bot) {
        return Ok(());
    }
    let db = &heard.engine.db;
    let summoned = search!(Entity =>
        MessageId eq added.message_id.to_string(), UserId eq added.user_id.to_string(),
        AcknowledgedAt isnull)
    .first(db)
    .await?;
    let Some(summoned) = summoned else {
        return Ok(());
    };
    let mut acknowledged = ActiveModel {
        id: Set(summoned.id),
        acknowledged_at: Set(Some(now())),
        ..<ActiveModel as Default>::default()
    };
    if summoned.status == PENDING {
        acknowledged.status = Set(ANSWERED.to_string());
        acknowledged.answered_at = Set(Some(now()));
    }
    let acknowledged = acknowledged.update(db).await?;
    let lang = language::spoken_on(db, guild_id).await;
    shown::refresh(&acknowledged, lang).await;
    Ok(())
}
