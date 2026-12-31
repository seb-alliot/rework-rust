//! Taking the question away once its time is over: it is optional, and would stay for ever
//! in the member's private messages.
// Bot: ticketSatisfactionService.ts, `scheduleCommentPromptExpiry`,
// `expirePendingCommentPrompts`.
use runique::{prelude::*, translation::Lang};

use super::{Survey, done};
use base_database::db::now;
use base_discord::requests::messages;
use discord_shared::{checks::failures::Failed, server::servers::is_served_here};
use entities_support::{ticket, ticket_satisfaction::Entity};
use guild_core::language;
use guild_tickets::cycle::finding::home_of;

/// How many are caught up with at once, after a long stop.
const AT_ONCE: u64 = 100;

/// A question just asked.
pub(super) struct Timer {
    pub(super) survey: Survey,
    pub(super) channel_id: String,
    pub(super) message_id: String,
    pub(super) rating: i32,
    /// The one of the member.
    pub(super) lang: Lang,
}

impl Timer {
    pub(super) fn start(self, engine: &AEngine, stays: Duration) {
        let engine = engine.clone();
        tokio::spawn(async move {
            tokio::time::sleep(stays).await;
            self.end(&engine.db).await;
        });
    }

    async fn end(self, db: &ADb) {
        let stored = match self.survey.stored(db).await {
            Ok(stored) => stored,
            Err(error) => {
                let ticket_id = self.survey.ticket_id.as_str();
                tracing::warn!(%error, ticket_id, "avis de satisfaction illisible");
                self.survey.forget_question(db).await;
                return;
            }
        };
        let is_settled = stored
            .as_ref()
            .is_some_and(|stored| stored.comment_prompt_expires_at.is_none());
        if !is_settled {
            // A comment may have come meanwhile.
            let rating = stored.as_ref().map_or(self.rating, |stored| stored.rating);
            let comment = stored.as_ref().and_then(|stored| stored.comment.as_deref());
            let ended = done(rating, comment, self.lang);
            close(&self.channel_id, &self.message_id, &ended).await;
            self.survey.forget_question(db).await;
        }
    }
}

/// The member may have deleted the message, or closed their private messages.
async fn close(channel_id: &str, message_id: &str, ended: &messages::Message) {
    if let Err(error) = messages::edit(channel_id, message_id, ended).await {
        tracing::debug!(%error, channel_id, "question de satisfaction non retirée");
    }
}

/// Takes away the questions whose timer was lost: the bot restarted.
pub async fn catch_up(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let over = search!(Entity =>
        CommentPromptExpiresAt lte now(),
        CommentPromptMessageId not_null)
    .limit(AT_ONCE)
    .all(db)
    .await?;
    if over.is_empty() {
        return Ok(());
    }
    let of_tickets = over.iter().map(|answer| answer.ticket_id.as_str());
    let tickets = ticket::Entity::find()
        .filter(ticket::Column::Id.is_in(of_tickets))
        .all(db)
        .await?;
    let homes: HashMap<&str, &str> = tickets
        .iter()
        .map(|ticket| (ticket.id.as_str(), home_of(ticket)))
        .collect();

    for answer in &over {
        let home = homes.get(answer.ticket_id.as_str()).copied();
        let home = home.unwrap_or(&answer.guild_id);
        // Another bot sent it, and only that one can write over it.
        if !is_served_here(home) {
            continue;
        }
        let place = (
            &answer.comment_prompt_channel_id,
            &answer.comment_prompt_message_id,
        );
        if let (Some(channel_id), Some(message_id)) = place {
            let lang = language::spoken_on(db, home).await;
            let ended = done(answer.rating, answer.comment.as_deref(), lang);
            close(channel_id, message_id, &ended).await;
        }
        // Even when it couldn't be: trying again at every pass would bring nothing.
        let survey = Survey {
            guild_id: answer.guild_id.clone(),
            home: home.to_string(),
            ticket_id: answer.ticket_id.clone(),
            user_id: answer.user_id.clone(),
        };
        survey.forget_question(db).await;
    }
    Ok(())
}
