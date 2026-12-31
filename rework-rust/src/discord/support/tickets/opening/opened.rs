//! What only the bot does once a ticket is open, wherever it was opened from.
// Bot: ticketService.ts, `followOpenedTicket`; tickets.module.ts, `ticket:created`.
use runique::prelude::{serde_json::Value, *};

use super::questions;
use crate::outside::first_answer;
use discord_auto_responses::tickets::on_opening;
use discord_shared::{
    checks::failures::Failed,
    module::{Request, Requested},
};
use entities_support::ticket::{Entity, Model};
use guild_tickets::cycle::opening::TICKET_OPENED;

/// `{ ticketId, asksQuestions }`.
pub const OPENED: Requested = Requested {
    name: TICKET_OPENED,
    run: |request| Box::pin(opened(request)),
};

/// Answers at once: the questions wait for the member for minutes.
async fn opened(request: &Request) -> Result<Value, Failed> {
    let Some(ticket_id) = request.body["ticketId"].as_str() else {
        return Err(Failed::Undelivered("ticket ouvert illisible"));
    };
    let asks_questions = request.body["asksQuestions"].as_bool().unwrap_or(false);
    let ticket = search!(Entity => Id eq ticket_id)
        .first(&request.engine.db)
        .await?;
    if let Some(ticket) = ticket {
        let (engine, guild_id) = (request.engine.clone(), request.guild_id.clone());
        tokio::spawn(async move { follow(&engine, &guild_id, &ticket, asks_questions).await });
    }
    Ok(Value::Null)
}

async fn follow(engine: &AEngine, guild_id: &str, ticket: &Model, asks_questions: bool) {
    // One asked for in private messages has no type: neither first answer nor questions.
    let has_type = ticket.ticket_type_id.is_some();
    let answering = async {
        if has_type {
            first_answer::to(engine, ticket).await;
        }
    };
    let asking = async {
        if let Err(why) = on_opening(engine, guild_id, ticket).await {
            tracing::warn!(%why, guild_id, "réponses automatiques d'un ticket non faites");
        }
        if !has_type || !asks_questions {
            return;
        }
        if let Err(why) = questions::ask_all(engine, guild_id, ticket).await {
            tracing::error!(%why, guild_id, "questions d'un ticket non posées");
        }
    };
    tokio::join!(answering, asking);
}
