//! `/ticket add` and `/ticket remove`: a member or a role let in the channel of the ticket,
//! or taken out of it.
use twilight_model::{
    application::interaction::application_command::CommandOptionValue,
    id::{Id, marker::RoleMarker},
};

use super::told_of;
use crate::{
    answers::{tell, tell_text},
    handling::actor,
    outside::begin,
    ticket_here::TicketHere,
};
use base_bot::told::business_events::{BusinessEvent, TicketParticipant, announce};
use base_discord::{
    requests::{changes::Target, messages::Message},
    rights::permissions::{
        ATTACH_FILES, EMBED_LINKS, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL,
    },
    server_content::{
        channel_rules::{self, RuleChange},
        channels,
    },
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use guild_tickets::{
    cycle::{NotDone, channel::ticket_channel, finding::home_of, success},
    records::journal,
};

const ALL_OF_TICKET: u128 =
    VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY | EMBED_LINKS | ATTACH_FILES;

/// Who is let in or taken out.
struct Named {
    id: String,
    is_role: bool,
}

impl Named {
    /// The `cible` of the command.
    fn by(call: &CommandCall) -> Option<Self> {
        let [subcommand] = call.command.options.as_slice() else {
            return None;
        };
        let CommandOptionValue::SubCommand(options) = &subcommand.value else {
            return None;
        };
        let id = options.iter().find_map(|option| match &option.value {
            CommandOptionValue::Mentionable(id) if option.name == "cible" => Some(id),
            _ => None,
        })?;
        let resolved = call.command.resolved.as_ref();
        let role_id: Id<RoleMarker> = id.cast();
        Some(Self {
            id: id.to_string(),
            is_role: resolved.is_some_and(|known| known.roles.contains_key(&role_id)),
        })
    }

    fn target(&self) -> Target<'_> {
        if self.is_role {
            Target::Role(&self.id)
        } else {
            Target::Member(&self.id)
        }
    }

    fn mention(&self) -> String {
        if self.is_role {
            format!("<@&{}>", self.id)
        } else {
            format!("<@{}>", self.id)
        }
    }
}

pub async fn add(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    let Some(named) = Named::by(call) else {
        return tell_text(call, "c7_ticket_err_invalid_target").await;
    };
    if !begin(call, here).await? {
        return Ok(());
    }
    let channel_id = here.ticket.channel_id.as_deref().unwrap_or_default();
    let let_in = let_in(channel_id, &named).await;
    tell_done(call, here, &named, "add", let_in).await
}

pub async fn remove(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    let Some(named) = Named::by(call) else {
        return tell_text(call, "c7_ticket_err_invalid_target").await;
    };
    if here.is_staff(call) && named.id == here.ticket.user_id {
        return tell_text(call, "c7_ticket_remove_err_owner").await;
    }
    if !begin(call, here).await? {
        return Ok(());
    }
    let channel_id = here.ticket.channel_id.as_deref().unwrap_or_default();
    let removed = channel_rules::remove(channel_id, &named.id, "").await;
    tell_done(call, here, &named, "remove", removed.map_err(NotDone::from)).await
}

async fn let_in(channel_id: &str, named: &Named) -> Result<(), NotDone> {
    let channel = channels::read(channel_id).await?;
    let missing = || NotDone::Failed("salon du ticket introuvable".to_string());
    let now = channel.ok_or_else(missing)?.rule_of(&named.id);
    let change = RuleChange {
        allow: ALL_OF_TICKET,
        ..RuleChange::default()
    };
    channel_rules::change(channel_id, named.target(), now, change, "").await?;
    Ok(())
}

/// Tells the ticket, the automations and who asked that `step` was `done`, or who asked why
/// it wasn't.
async fn tell_done(
    call: &CommandCall,
    here: &TicketHere,
    named: &Named,
    step: &str,
    done: Result<(), NotDone>,
) -> Result<(), Failed> {
    let text = |name: &str| format!("c7_ticket_{step}_{name}");
    if let Err(why) = done {
        let why = told_of(why).unwrap_or_else(|| said(call.lang, "c7_ticket_unknown_error"));
        let why = [("error", why.as_str())];
        return tell(call, said_with(call.lang, &text("err_failed"), &why)).await;
    }

    let (ticket, actor) = (&here.ticket, actor(call));
    let participant = TicketParticipant {
        ticket_id: ticket.id.to_string(),
        target_id: named.id.clone(),
        target_type: if named.is_role { "role" } else { "user" },
        actor_id: actor.id.to_string(),
        channel_id: ticket.channel_id.clone(),
    };
    let event = if step == "add" {
        BusinessEvent::TicketParticipantAdded(participant)
    } else {
        BusinessEvent::TicketParticipantRemoved(participant)
    };
    announce(&ticket.guild_id, &event);

    let mention = named.mention();
    if let Some(channel_id) = &ticket.channel_id {
        let lang = journal::spoken(&call.engine, home_of(ticket)).await;
        let values = [("mention", mention.as_str()), ("userId", actor.id)];
        let told = said_with(lang, &text("embed_desc"), &values);
        let told = success(said(lang, &text("embed_title")), told).await;
        ticket_channel::post(channel_id, &Message::embed(told)).await;
    }
    let mention = [("mention", mention.as_str())];
    tell(call, said_with(call.lang, &text("success"), &mention)).await
}
