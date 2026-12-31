//! What a member thinks of the support, told in the private message they get once their
//! ticket is closed: a mark, then a comment if they wish. The survey itself is sent by
//! `guild_tickets::cycle::ending::satisfaction_survey`.
// Bot: interactionHandler.ts, ticketSatisfactionService.ts.
mod cleaned;
pub mod comments;
pub mod expiry;
pub mod marks;
mod published;

use runique::{prelude::*, translation::Lang};

use base_database::data_server::data_server_of;
use base_discord::requests::messages::{Embed, Message};
use base_writing::sent_values::cut_text;
use discord_shared::language::{said, said_with};
use entities_support::{
    ticket,
    ticket_satisfaction::{ActiveModel, Column, Entity, Model},
};
use guild_tickets::{
    cycle::{self, ending::satisfaction_survey::emoji_of, finding::home_of},
    records::journal,
};

/// The most a field of an embed takes.
const LONGEST_FIELD: usize = 1024;

/// The survey of a ticket, answered by its member.
#[derive(Clone)]
struct Survey {
    /// The server the answer is kept under: the main one of a network.
    guild_id: String,
    /// The server the ticket was opened on, whose settings count.
    home: String,
    ticket_id: String,
    user_id: String,
}

impl Survey {
    /// The one a button or a form named `prefix:server:ticket` is about, with its ticket
    /// if it is still there; `None` for another name.
    async fn of(
        db: &ADb,
        custom_id: &str,
        user_id: &str,
    ) -> Result<Option<(Self, Option<ticket::Model>)>, DbErr> {
        let mut parts = custom_id.split(':').skip(1);
        let (Some(guild_id), Some(ticket_id)) = (parts.next(), parts.next()) else {
            return Ok(None);
        };
        if guild_id.is_empty() || ticket_id.is_empty() {
            return Ok(None);
        }
        let ticket = ticket::Entity::find_by_id(ticket_id).one(db).await?;
        let (kept_under, home) = match &ticket {
            Some(ticket) => (ticket.guild_id.clone(), home_of(ticket).to_string()),
            None => {
                let kept_under = data_server_of(db, guild_id, Entity).await;
                (kept_under, guild_id.to_string())
            }
        };
        let survey = Self {
            guild_id: kept_under,
            home,
            ticket_id: ticket_id.to_string(),
            user_id: user_id.to_string(),
        };
        Ok(Some((survey, ticket)))
    }

    async fn stored(&self, db: &ADb) -> Result<Option<Model>, DbErr> {
        search!(Entity =>
            GuildId eq self.guild_id.as_str(),
            TicketId eq self.ticket_id.as_str(),
            UserId eq self.user_id.as_str())
        .first(db)
        .await
    }

    /// Whether there was an answer to write this on.
    async fn write(&self, db: &ADb, changes: ActiveModel) -> Result<bool, DbErr> {
        let written = Entity::update_many()
            .set(changes)
            .filter(Column::GuildId.eq(self.guild_id.as_str()))
            .filter(Column::TicketId.eq(self.ticket_id.as_str()))
            .filter(Column::UserId.eq(self.user_id.as_str()))
            .exec(db)
            .await?;
        Ok(written.rows_affected > 0)
    }

    /// The question about a comment is settled: nothing is left to take away later.
    async fn forget_question(&self, db: &ADb) {
        let settled = ActiveModel {
            comment_prompt_channel_id: Set(None),
            comment_prompt_message_id: Set(None),
            comment_prompt_expires_at: Set(None),
            ..<ActiveModel as Default>::default()
        };
        if let Err(error) = self.write(db, settled).await {
            let ticket_id = self.ticket_id.as_str();
            tracing::error!(%error, ticket_id, "question de satisfaction non refermée");
        }
    }
}

/// What the survey becomes once answered, or left at the mark: without buttons.
fn done(rating: i32, comment: Option<&str>, lang: Lang) -> Message {
    let mut embed = cycle::embed(
        said(lang, "y6_tsat_thanks_title"),
        rated(rating, lang),
        journal::SUCCESS,
    );
    if let Some(comment) = comment.filter(|comment| !comment.is_empty()) {
        let comment = cut_text(comment, LONGEST_FIELD).to_string();
        embed
            .fields
            .push((said(lang, "y6_tsat_your_comment"), comment, false));
    }
    Message::embed(embed).with_components(Vec::new())
}

/// The same, for a mark that is no longer kept.
fn thanked(lang: Lang) -> Message {
    let embed = Embed {
        title: said(lang, "x2_ih_sat_thanks_title"),
        color: journal::SUCCESS,
        ..Embed::default()
    };
    Message::embed(embed).with_components(Vec::new())
}

fn done_or_thanked(stored: Option<&Model>, lang: Lang) -> Message {
    match stored {
        Some(stored) => done(stored.rating, stored.comment.as_deref(), lang),
        None => thanked(lang),
    }
}

/// « You gave the mark … ».
fn rated(rating: i32, lang: Lang) -> String {
    let mark = rating.to_string();
    let values = [("emoji", emoji_of(rating)), ("rating", &*mark)];
    said_with(lang, "y6_tsat_rated", &values)
}
