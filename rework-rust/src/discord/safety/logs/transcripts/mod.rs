//! What was said in a channel, kept on a page of the dashboard: `/transcript`
//! (`commands/moderation/transcript.ts`) and the two menus of a message
//! (`messageTranscript.ts`).
pub mod from_message;
mod generated;
mod reading;
mod saved;

use runique::prelude::*;
use twilight_model::guild::Permissions;

use base_discord::{
    requests::messages::Message,
    server_content::channels::{self, Found},
};
use discord_shared::{
    checks::failures::Failed,
    language::said,
    sending::calls::{Call, CommandCall},
};
use guild_tickets::cycle::{self, NotDone};

pub async fn transcript(call: &CommandCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let Some(guild_id) = call.guild_id.as_deref() else {
        return tell(call, "b4_transcript_guild_only").await;
    };
    if !is_of_staff(call, guild_id).await? {
        return tell(call, "b4_transcript_no_permission").await;
    }
    let answer = match call.path().as_slice() {
        ["generer"] => generated::generate(call, guild_id).await,
        ["liste"] => {
            let channel = call.channel("salon").map(|channel| channel.id.to_string());
            saved::list(call, guild_id, channel, None).await
        }
        ["rechercher"] => saved::list(call, guild_id, None, call.text("requete")).await,
        ["supprimer"] => saved::delete(call, guild_id).await,
        _ => Message::text(said(call.lang, "b4_transcript_unknown_subcommand")),
    };
    call.edit_answer(&answer).await
}

async fn tell(call: &Call, name: &str) -> Result<(), Failed> {
    call.edit_answer(&Message::text(said(call.lang, name)))
        .await
}

/// Whether the member manages the messages, moderates, or handles the ticket of the channel.
async fn is_of_staff(call: &Call, guild_id: &str) -> Result<bool, DbErr> {
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    let manages = Permissions::ADMINISTRATOR | Permissions::MANAGE_MESSAGES;
    if permissions.is_some_and(|may| may.intersects(manages)) {
        return Ok(true);
    }
    let channel_id = call.channel_ids.first().map_or("", String::as_str);
    cycle::is_ticket_staff(&call.engine.db, guild_id, channel_id, &call.role_ids).await
}

/// The channel the member is in, when it is a plain text one: neither a thread nor the
/// announcements.
async fn text_channel(call: &Call) -> Result<Option<Found>, NotDone> {
    let Some(channel_id) = call.channel_ids.first() else {
        return Ok(None);
    };
    let found = channels::read(channel_id).await?;
    Ok(found.filter(Found::is_text))
}
