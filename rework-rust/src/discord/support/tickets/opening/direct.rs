//! A ticket asked for without the panel: a form, then private messages with the staff of the
//! server.
// Bot: ticket.ts, `handleOpen`; interactionHandler.ts, `ticket:dm_guild_select`;
// ticketService.ts, `handleDmDirectTicket`.
use super::{
    asker, conclude,
    form::{DESCRIPTION, LONGEST_TITLE, REASON, description_field, reason_field},
    recording_notice, refusal,
    servers_shared::is_member,
};
use crate::{
    TICKETS,
    answers::{kept_out, tell, tell_text},
};
use base_database::{data_server::data_server_of, server_part::ServerPart};
use base_discord::{Refusal, server_content::server};
use base_writing::{format::is_discord_id, sent_values::cut_text};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::Form,
    sending::calls::{Call, ComponentCall, FormCall},
    server::servers::{is_served_here, runs},
};
use entities_support::ticket::{self, TicketStatus};
use guild_tickets::{
    cycle::opening::{self, going_on, open_direct},
    records::journal,
    setup::settings::TicketSettings,
};

const SENT: &str = "modal:ticket:open:dm_direct:";

/// The names of the texts of the form.
pub struct Texts {
    title: &'static str,
    /// What the title calls the server.
    server: &'static str,
    reason: &'static str,
    reason_hint: &'static str,
    description: &'static str,
    description_hint: &'static str,
}

pub const OF_COMMAND: Texts = Texts {
    title: "c7_ticket_open_modal_title",
    server: "guildName",
    reason: "c7_ticket_open_modal_reason_label",
    reason_hint: "c7_ticket_open_modal_reason_placeholder",
    description: "c7_ticket_open_modal_desc_label",
    description_hint: "c7_ticket_open_modal_desc_placeholder",
};

const OF_MENU: Texts = Texts {
    title: "x2_ih_ticket_dm_title",
    server: "name",
    reason: "x2_ih_ticket_dm_subject",
    reason_hint: "x2_ih_ticket_dm_subject_placeholder",
    description: "x2_ih_ticket_dm_description",
    description_hint: "x2_ih_ticket_dm_description_placeholder",
};

/// `ticket:dm_guild_select`: the server chosen among those the member shares with the bot.
pub async fn server_chosen(call: &ComponentCall) -> Result<(), Failed> {
    match call.values.first() {
        Some(guild_id) => offer(call, guild_id, &OF_MENU).await,
        None => Ok(()),
    }
}

/// Opens the form for the server `guild_id`, unless something keeps the member from it.
// Bot: whoever knew the identifier of a server could write to its staff: nothing looked at
// whether they were in it.
pub async fn offer(call: &Call, guild_id: &str, texts: &Texts) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let absent = "c7_ticket_open_err_bot_not_present";
    if !is_discord_id(guild_id) || !is_served_here(guild_id) {
        return tell_text(call, absent).await;
    }
    let known = server::server(guild_id).await.map_err(Refusal::from)?;
    let Some(server) = (*known).as_ref() else {
        return tell_text(call, absent).await;
    };
    if call.guild_id.is_none() && !is_member(guild_id, &call.user_id).await? {
        return tell_text(call, "c7_ticket_open_err_no_guild_found").await;
    }
    if !runs(&call.engine, guild_id, TICKETS).await? {
        let guild = [("guild", server.name.as_str())];
        return tell(
            call,
            said_with(lang, "x1_ticketcmd_module_disabled", &guild),
        )
        .await;
    }
    if TicketSettings::of_server(db, guild_id).await?.is_none() {
        return tell_text(call, "c7_ticket_open_err_guild_not_configured").await;
    }
    let data_id = data_server_of(db, guild_id, ticket::Entity).await;
    if let Some(entry) = opening::kept_out(db, &data_id, &call.user_id).await? {
        return tell(call, kept_out(&entry, lang)).await;
    }
    if let Some(status) = going_on(db, guild_id, &call.user_id).await? {
        let name = match status {
            TicketStatus::Pending => "c7_ticket_open_err_pending_request",
            TicketStatus::Queued => "c7_ticket_open_err_queued",
            _ => "c7_ticket_open_err_existing_ticket",
        };
        let guild = [("guildName", server.name.as_str())];
        return tell(call, said_with(lang, name, &guild)).await;
    }

    let title = said_with(lang, texts.title, &[(texts.server, &server.name)]);
    let title = cut_text(&title, LONGEST_TITLE);
    let reason = reason_field(said(lang, texts.reason_hint));
    let description = description_field(said(lang, texts.description_hint));
    let form = Form::new(format!("{SENT}{guild_id}"), title)
        .with(said(lang, texts.reason), reason)
        .with(said(lang, texts.description), description);
    call.open_form(&form).await
}

/// `modal:ticket:open:dm_direct:{server}`. The member is answered in the language of that
/// server.
pub async fn sent(call: &FormCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let engine = &call.engine;
    let guild_id = call.custom_id.strip_prefix(SENT).unwrap_or_default();
    let lang = journal::spoken(engine, guild_id).await;
    let Some(settings) = TicketSettings::of_server(&engine.db, guild_id).await? else {
        return conclude(call, said(lang, "y3_ticket_server_not_configured")).await;
    };
    let written = |name: &str| call.text(name).unwrap_or_default();
    let opened = open_direct(
        engine,
        (guild_id, &settings),
        asker(call),
        (written(REASON), written(DESCRIPTION)),
        recording_notice::show(call, &settings),
    );
    let told = opened.await.unwrap_or_else(|why| refusal(why, lang));
    conclude(call, told).await
}
