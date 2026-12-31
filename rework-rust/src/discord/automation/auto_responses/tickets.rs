//! The automatic answers and the tickets: closing the one a message was written in, and
//! answering what a new one says.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use super::messages::Triggered;
use base_database::data_server::data_server;
use base_discord::{Refusal, server_content::server};
use discord_shared::{checks::failures::Failed, language::said_with};
use entities_automations::auto_response;
use entities_support::ticket::{Model, TicketStatus};
use guild_tickets::{
    cycle::{Actor, ending::closing, finding},
    records::journal::spoken,
};
use guild_workflows::answering::{
    delivery::{self, Asked},
    response::{Answer, Names},
    roles,
    rules::{self, Rule, RuleSettings, Text},
};

const ON_TICKETS: &str = "TICKET";
/// The rule reads the description of the ticket, instead of its subject.
const DESCRIPTION: &str = "description";

/// Closes the ticket of this channel or of this thread, taken in charge or not, for the
/// author of the message; nothing elsewhere.
// Looked for among the tickets of the server: one kept on the server of the staff was never
// found.
pub async fn close(triggered: &Triggered<'_>) -> Result<(), DbErr> {
    let db = &triggered.engine.db;
    let ticket = finding::in_channel(db, triggered.guild_id, &triggered.channel_id).await?;
    let is_open =
        |ticket: &Model| matches!(ticket.status, TicketStatus::Open | TicketStatus::Claimed);
    let Some(ticket) = ticket.filter(is_open) else {
        return Ok(());
    };
    let actor = Actor {
        id: &triggered.user_id,
        username: &triggered.message.author.name,
    };
    closing::close(triggered.engine, &ticket.id, &actor).await?;
    Ok(())
}

/// A rule on the tickets, and those it is for.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "auto_response::Entity")]
struct TicketRule {
    #[sea_orm(nested)]
    settings: RuleSettings,
    ticket_type_id: Option<String>,
    ticket_question_label: Option<String>,
}

/// Follows every rule of the server the ticket that just opened matches, the oldest first.
/// `guild_id` is the server it was opened on. What fails in one is logged, and the rest
/// goes on.
// Bot: autoResponseService.ts, `handleTicketTrigger`.
pub async fn on_opening(engine: &AEngine, guild_id: &str, ticket: &Model) -> Result<(), Failed> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let rules: Vec<TicketRule> = search!(
        auto_response::Entity =>
        GuildId eq data_id,
        Enabled eq true,
        TriggerType eq ON_TICKETS,
        asc CreatedAt,
        asc Id
    )
    .into_select()
    .into_partial_model()
    .all(db)
    .await?;
    let matching: Vec<Rule> = rules
        .into_iter()
        .filter_map(|rule| matched(rule, ticket))
        .collect();
    if matching.is_empty() {
        return Ok(());
    }

    let (server, member) = tokio::join!(
        server::server(guild_id),
        server::member(guild_id, &ticket.user_id),
    );
    let server = server.map_err(Refusal::from)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    let member = member.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "auteur du ticket illisible");
        Arc::new(None)
    });
    let member = (*member).as_ref();
    let lang = spoken(engine, guild_id).await;
    let from = [("server", server.name.as_str())];
    let sent_from = said_with(lang, "y3_patch_sent_from", &from);
    // The thread first: a ticket in private messages has the staff's.
    let channel_id = ticket.thread_id.as_deref().or(ticket.channel_id.as_deref());
    let names = Names {
        user_id: &ticket.user_id,
        shown: member.map_or(&*ticket.username, server::Member::shown_name),
        username: member.map_or(&ticket.username, |member| &member.user.username),
        server: &server.name,
        channel_id,
    };
    let asked = Asked {
        guild_id,
        user_id: &ticket.user_id,
        channel_id,
        message_id: None,
        sent_from: &sent_from,
    };
    for Rule { settings: rule, .. } in &matching {
        rules::count_use(db, &rule.id).await;
        if member.is_some() {
            roles::change(guild_id, &ticket.user_id, rule).await;
        }
        if let Some(answer) = Answer::drawn(rule.response.as_deref(), &names) {
            delivery::send(db, rule, &answer, &asked).await;
        }
        if rule.close_ticket
            && let Err(error) = close_as_bot(engine, ticket).await
        {
            tracing::error!(%error, guild_id, rule = %rule.id, "ticket non fermé par une réponse automatique");
        }
    }
    Ok(())
}

/// The rule, ready, when it is for this type of ticket and finds its words there.
fn matched(rule: TicketRule, ticket: &Model) -> Option<Rule> {
    let kind = rule.ticket_type_id.filter(|kind| !kind.is_empty());
    if kind.is_some() && kind != ticket.ticket_type_id {
        return None;
    }
    let text = if rule.ticket_question_label.as_deref() == Some(DESCRIPTION) {
        &ticket.description
    } else {
        &ticket.reason
    };
    if text.is_empty() {
        return None;
    }
    let rule = Rule::new(rule.settings);
    rule.matches(&Text::new(text)).then_some(rule)
}

async fn close_as_bot(engine: &AEngine, ticket: &Model) -> Result<(), Failed> {
    let bot_id = server::bot_id().await.map_err(Refusal::from)?;
    let bot = server::ask_user(&bot_id).await.map_err(Refusal::from)?;
    let actor = Actor {
        id: &bot_id,
        username: bot.as_ref().map_or("System", |bot| &bot.username),
    };
    closing::close(engine, &ticket.id, &actor).await?;
    Ok(())
}
