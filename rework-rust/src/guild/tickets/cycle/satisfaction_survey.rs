//! What the member of a closed ticket thinks of the support, asked in private.
// Bot: ticketSatisfactionService.ts, `sendSatisfactionSurvey`.
use runique::{prelude::*, utils::aliases::ADb};

use super::{embed, said, said_with, tell_member};
use crate::records::journal;
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::format::is_discord_id;
use entities_support::{ticket::Model, ticket_satisfaction};
use guild_core::language;

const MARKS: [(&str, &str, Style); 5] = [
    ("1", "😡", Style::Danger),
    ("2", "😕", Style::Danger),
    ("3", "😐", Style::Secondary),
    ("4", "🙂", Style::Success),
    ("5", "🤩", Style::Success),
];

/// How many letters of the ticket's identifier the member is shown.
const SHOWN_LETTERS: usize = 6;

/// Asks once: a ticket closed again after an answer asks nothing.
pub(super) async fn send(db: &ADb, ticket: &Model) -> Result<(), DbErr> {
    let (guild_id, user_id) = (&ticket.guild_id, &ticket.user_id);
    // A ticket from the web or by mail names no Discord account.
    if !is_discord_id(user_id) {
        return Ok(());
    }
    let answered = search!(ticket_satisfaction::Entity =>
        GuildId eq guild_id.as_str(), TicketId eq ticket.id.as_str(), UserId eq user_id.as_str())
    .count(db)
    .await?;
    if answered > 0 {
        return Ok(());
    }

    let lang = language::chosen(db, guild_id).await;
    let start = ticket.id.char_indices().rev().nth(SHOWN_LETTERS - 1);
    let end_of_id = start.map_or(ticket.id.as_str(), |(at, _)| &ticket.id[at..]);
    let asked = Embed {
        footer: Some(said_with(
            &lang,
            "y6_tsat_survey_footer",
            &[("id", end_of_id)],
        )),
        ..embed(
            said(&lang, "y6_tsat_survey_title"),
            said(&lang, "y6_tsat_survey_desc"),
            journal::PRIMARY,
        )
    };
    let buttons = MARKS.map(|(mark, emoji, style)| {
        let name = format!("satisfaction:{guild_id}:{}:{mark}", ticket.id);
        Button::new(style, name, mark).with_emoji(emoji)
    });
    let message = Message::embed(asked).with_components(vec![Component::buttons(buttons.into())]);
    if let Err(refusal) = tell_member(guild_id, &lang, user_id, message).await {
        tracing::debug!(%refusal, "enquête de satisfaction non remise");
    }
    Ok(())
}
