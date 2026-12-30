//! The messages written before AegisAI listened, or while it couldn't: read again to be
//! counted ([`history`]), or for it to learn from ([`training`]). Nothing is ever removed
//! nor sanctioned for them.
// Bot: aegis.module.ts, `buildMessageJob`.
mod channels;
pub mod history;
pub mod training;
mod training_state;

use runique::prelude::*;

use self::channels::Channel;
use super::{
    messages::LONGEST_EXCERPT,
    queue::{Job, Purpose, Source},
    scope::{Place, is_member_left_alone},
    settings::Settings,
    text::{excerpt, prepare},
};
use crate::refused;
use base_discord::{
    requests::messages::Posted,
    server_content::server::{self, Server},
};
use base_writing::format::created_at_of_id;
use discord_shared::failures::Failed;

/// How many messages Discord gives at once.
const PAGE: u8 = 100;

/// Discord's numbers for what a member writes: a message, an answer, a command.
const WRITTEN: [u8; 4] = [0, 19, 20, 23];

/// What reads the old messages of a server.
struct Reading<'a> {
    engine: &'a AEngine,
    server: &'a Server,
    purpose: Purpose,
    /// Whether each author is left alone: their roles aren't in the old messages.
    left_alone: HashMap<String, bool>,
}

impl<'a> Reading<'a> {
    fn of(engine: &'a AEngine, server: &'a Server, purpose: Purpose) -> Self {
        Self {
            engine,
            server,
            purpose,
            left_alone: HashMap::new(),
        }
    }

    /// `None` for a message AegisAI wouldn't be given either if it was written now.
    async fn job_of(
        &mut self,
        channel: &Channel,
        message: &Posted,
        settings: &Settings,
    ) -> Result<Option<Job>, Failed> {
        let author = &message.author;
        let is_written = WRITTEN.contains(&message.kind);
        if !is_written || author.bot || message.webhook_id.is_some() {
            return Ok(None);
        }
        let Some(text) = prepare(&message.content) else {
            return Ok(None);
        };
        let db = &self.engine.db;
        let channel_id = channel.id.to_string();
        let place = Place {
            server: self.server,
            channel_id: &channel_id,
            kind: channel.kind,
            parent_id: channel.parent_id.as_deref(),
        };
        if !place.is_looked_at(db, settings).await? {
            return Ok(None);
        }
        if !settings.analyze_exempt
            && (place.is_left_alone(db, settings).await?
                || self.is_author_left_alone(&author.id, settings).await?)
        {
            return Ok(None);
        }
        let Some(at) = created_at_of_id(&message.id) else {
            return Ok(None);
        };
        Ok(Some(Job {
            source: Source::Message,
            purpose: self.purpose,
            guild_id: self.server.id().to_string(),
            counted_in: place.counted_in().to_string(),
            channel_id: channel_id.clone(),
            message_id: Some(message.id.clone()),
            author_id: author.id.clone(),
            text,
            excerpt: excerpt(&message.content, LONGEST_EXCERPT),
            // Nobody is judged on an old message.
            target_id: None,
            is_exempt: false,
            is_counted: self.purpose == Purpose::Past,
            at: at.and_utc().timestamp_millis(),
        }))
    }

    /// Who left the server has no role any more.
    async fn is_author_left_alone(
        &mut self,
        author_id: &str,
        settings: &Settings,
    ) -> Result<bool, Failed> {
        if let Some(is_alone) = self.left_alone.get(author_id) {
            return Ok(*is_alone);
        }
        let member = server::member(self.server.id(), author_id)
            .await
            .map_err(refused)?;
        let is_alone = match (*member).as_ref() {
            Some(member) => {
                is_member_left_alone(&self.engine.db, self.server, member, settings).await?
            }
            None => false,
        };
        self.left_alone.insert(author_id.to_string(), is_alone);
        Ok(is_alone)
    }
}
