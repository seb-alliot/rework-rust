//! `/ticket move`: another type, so another team, chosen among those of the server.
use runique::prelude::DbErr;

use super::told_of;
use crate::{
    answers::{tell, tell_text},
    handling::actor,
    outside::{begin, tell_why},
    ticket_here::TicketHere,
};
use base_database::server_part::ServerPart;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::said_with,
    sending::calls::{CommandCall, Suggestion},
};
use guild_tickets::{
    cycle::{
        finding::{home_of, in_channel},
        limits::panel_types::PanelType,
        staff_work::transferring::transfer,
    },
    setup::settings::TicketSettings,
};

const MOST_SUGGESTED: usize = 25;
const LONGEST_NAME: usize = 100;

pub async fn pass(call: &CommandCall, here: TicketHere) -> Result<(), Failed> {
    if !begin(call, &here).await? {
        return Ok(());
    }
    let type_id = call.text("type").unwrap_or_default();
    let reason = call.text("raison").unwrap_or_default();
    // It tells the journal itself.
    match transfer(&call.engine, here.ticket, type_id, &actor(call), reason).await {
        Ok(Some(ticket)) => {
            let label = ticket.ticket_type_label.unwrap_or_default();
            let label = [("type", label.as_str())];
            tell(call, said_with(call.lang, "c7_ticket_move_success", &label)).await
        }
        Ok(None) => tell_text(call, "c7_ticket_move_err_unknown_type").await,
        Err(why) => tell_why(call, told_of(why)).await,
    }
}

/// Suggests the types whose name holds what is typed.
pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let settings = match call.guild_id.as_deref() {
        Some(guild_id) => settings_here(call, guild_id).await?,
        None => None,
    };
    let Some(settings) = settings else {
        return call.suggest(&[]).await;
    };
    let typed = call.typed().map_or("", |(_, typed)| typed).to_lowercase();
    let types = PanelType::all(&settings, &call.lang).into_iter();
    let types = types.filter(|kind| kind.label.to_lowercase().contains(&typed));
    let suggestions: Vec<Suggestion> = types
        .take(MOST_SUGGESTED)
        .map(|kind| Suggestion {
            name: cut_text(&kind.label, LONGEST_NAME).to_string(),
            value: kind.id,
        })
        .collect();
    call.suggest(&suggestions).await
}

/// The settings of the server of the ticket: it isn't this one on the server of the staff.
async fn settings_here(
    call: &CommandCall,
    guild_id: &str,
) -> Result<Option<TicketSettings>, DbErr> {
    let db = &call.engine.db;
    let ticket = match call.channel_ids.first() {
        Some(channel_id) => in_channel(db, guild_id, channel_id).await?,
        None => None,
    };
    let home = ticket.as_ref().map_or(guild_id, home_of);
    TicketSettings::of_server(db, home).await
}
