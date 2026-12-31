//! A member who leaves with tickets under way: the staff is asked what becomes of them.
// Bot: tickets.module.ts, `member:leave`.
use runique::{prelude::*, translation::Lang};
use twilight_model::gateway::event::Event;

use base_database::{data_server::data_server_of, server_part::ServerPart};
use base_discord::requests::messages::{
    self, Message,
    components::{Button, Component, Style},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    module::Heard,
};
use entities_support::ticket::{Entity, Model, TicketStatus};
use guild_tickets::{
    cycle::{
        channel::ticket_channel,
        embed,
        staff_work::roles::{TicketRoles, mentions},
    },
    records::journal,
    setup::settings::TicketSettings,
};

pub async fn on_member_gone(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberRemove(gone)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let engine = &heard.engine;
    let db = &engine.db;
    let user_id = gone.user.id.to_string();
    let data_id = data_server_of(db, guild_id, Entity).await;
    let mut tickets = search!(Entity =>
        GuildId eq data_id, UserId eq user_id.as_str(),
        Status in ([TicketStatus::Open, TicketStatus::Claimed]), ChannelId not_null)
    .all(db)
    .await?;
    // Bot: leaving any server of a network was told in the tickets of all the others.
    tickets.retain(|ticket| {
        let opened_on = ticket.origin_guild_id.as_deref();
        opened_on.is_none_or(|opened_on| opened_on.is_empty() || opened_on == guild_id)
    });
    if tickets.is_empty() {
        return Ok(());
    }
    let settings = TicketSettings::of_server(db, guild_id).await?;
    let lang = journal::spoken(engine, guild_id).await;
    for ticket in &tickets {
        ask_staff(guild_id, ticket, settings.as_ref(), lang).await;
    }
    Ok(())
}

/// A channel out of reach doesn't keep the others from being told.
async fn ask_staff(guild_id: &str, ticket: &Model, settings: Option<&TicketSettings>, lang: Lang) {
    let channel = match ticket.channel_id.as_deref() {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let Some(channel) = channel.filter(|channel| channel.takes_messages()) else {
        return;
    };
    // An old ticket doesn't say where it was opened: its channel does.
    let is_here = channel.guild_id.as_deref() == Some(guild_id);
    if ticket.origin_guild_id.is_none() && !is_here {
        return;
    }
    let button = |action: &str, style: Style, emoji: &str| {
        let label = said(lang, &format!("x2_tickets_module_{action}"));
        Button::new(style, format!("ticket:{action}:{}", ticket.id), label).with_emoji(emoji)
    };
    let about = [("userId", ticket.user_id.as_str())];
    let told = embed(
        said(lang, "x2_tickets_module_leave_title"),
        said_with(lang, "x2_tickets_module_leave_description", &about),
        journal::WARNING,
    );
    let message = Message {
        content: settings.and_then(|settings| staff_named(settings, ticket)),
        ..Message::embed(told)
    }
    .with_components(vec![Component::buttons(vec![
        button("close", Style::Secondary, "🔒"),
        button("delete", Style::Danger, "🗑️"),
    ])]);
    if let Err(refusal) = messages::post_or_why(&channel.id, &message).await {
        let why = refusal.in_full();
        tracing::warn!(why, ticket_id = %ticket.id, "départ du membre non dit dans son ticket");
    }
}

/// The roles of the ticket, else the one of the moderators. They are named, not notified, as
/// by the TypeScript bot.
fn staff_named(settings: &TicketSettings, ticket: &Model) -> Option<String> {
    let type_id = ticket.ticket_type_id.as_deref();
    let roles = TicketRoles::of(settings, type_id, ticket.staff_role_id.as_deref());
    mentions(&roles.ping).or_else(|| {
        let moderators = settings.moderator_role_id.as_deref();
        let moderators = moderators.filter(|id| !id.is_empty());
        moderators.map(|id| format!("<@&{id}>"))
    })
}
