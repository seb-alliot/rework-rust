//! Telling the staff, in the ticket, that an objective is about to be missed, then that it
//! was: the priority may then go up.
// Bot: ticketSlaService.ts.
use runique::{prelude::*, sea_orm::Condition, translation::Lang};

use super::{Followed, absent_among, followed, holder};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Mentions, Message},
    server_content::channels::Found,
};
use discord_shared::language::{said, said_with};
use entities_servers::guild;
use entities_support::ticket::{ActiveModel, Column, Entity, Model};
use guild_tickets::{
    cycle::{
        channel::ticket_channel,
        limits::pauses,
        staff_work::roles::{TicketRoles, mentions},
    },
    quality::service_alerts::{Alert, Objective, alert_due, raised},
    records::journal,
    setup::settings::TicketSettings,
};

pub(super) async fn warn_staff(engine: &AEngine) -> Result<(), DbErr> {
    let db = &engine.db;
    let asked = Condition::all().add(guild::Column::TicketSlaAlertsEnabled.eq(true));
    let wanted = Condition::all().add(pauses::not_paused());
    for server in followed(engine, asked, wanted).await? {
        let Followed {
            guild_id,
            settings,
            tickets,
        } = &server;
        let now = now();
        let due: Vec<(&Model, Alert)> = tickets
            .iter()
            .filter_map(|ticket| Some((ticket, alert_due(ticket, settings, now)?)))
            .collect();
        if due.is_empty() {
            continue;
        }
        let lang = journal::spoken(engine, guild_id).await;
        let holders = due
            .iter()
            .filter_map(|(ticket, _)| holder(ticket))
            .collect();
        let absent = absent_among(db, guild_id, holders).await?;
        for (ticket, alert) in due {
            let is_raised = alert.is_missed && settings.ticket_sla_escalate_priority;
            let priority = is_raised.then(|| raised(&ticket.priority));
            // Who is absent is left alone: the role takes over.
            let owner = holder(ticket).filter(|id| !absent.contains(*id));
            if tell(ticket, settings, lang, alert, priority, owner).await {
                note_alert(db, ticket, alert, priority).await?;
                tell_pages(&ticket.guild_id, live_updates::TICKETS);
            }
        }
    }
    Ok(())
}

/// Whether the alert was posted.
async fn tell(
    ticket: &Model,
    settings: &TicketSettings,
    lang: Lang,
    alert: Alert,
    priority: Option<&str>,
    owner: Option<&str>,
) -> bool {
    let channel = match ticket_channel::place_of(ticket) {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let Some(channel) = channel.filter(Found::takes_messages) else {
        return false;
    };

    let users: Vec<String> = owner.into_iter().map(str::to_string).collect();
    // The warning is for who has the ticket; the miss goes up to the supervisors too.
    let roles = if owner.is_some() && !alert.is_missed {
        Vec::new()
    } else {
        called_roles(ticket, settings, alert)
    };
    let named = owner.map(|id| format!("<@{id}>"));
    let target: Vec<String> = named.into_iter().chain(mentions(&roles)).collect();
    let (target, member) = (target.join(" "), format!("<@{}>", ticket.user_id));
    let kind = match alert.objective {
        Objective::FirstResponse => "tksla_kind_first_response",
        Objective::Resolution => "tksla_kind_resolution",
    };
    let kind = said(lang, kind);
    let stage = if alert.is_missed {
        "tksla_breach"
    } else {
        "tksla_warn"
    };
    let values = [("target", &*target), ("member", &*member), ("kind", &*kind)];
    let mut text = said_with(lang, stage, &values);
    if let Some(priority) = priority.filter(|priority| *priority != ticket.priority) {
        let values = [("priority", priority)];
        text.push(' ');
        text.push_str(&said_with(lang, "tksla_priority_raised", &values));
    }

    let message = Message::text(text.trim()).notifying(Mentions::Only { users, roles });
    match messages::post(&channel.id, &message).await {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(%error, ticket_id = %ticket.id, "alerte de délai impossible");
            false
        }
    }
}

fn called_roles(ticket: &Model, settings: &TicketSettings, alert: Alert) -> Vec<String> {
    let TicketRoles {
        supervisors, ping, ..
    } = TicketRoles::of(
        settings,
        ticket.ticket_type_id.as_deref(),
        ticket.staff_role_id.as_deref(),
    );
    let mut roles = if alert.is_missed {
        supervisors
    } else {
        Vec::new()
    };
    for role in ping {
        // Discord refuses a list that names a role twice.
        if !roles.contains(&role) {
            roles.push(role);
        }
    }
    roles
}

/// Only once it is posted: one refused is tried again at the next pass.
async fn note_alert(
    db: &ADb,
    ticket: &Model,
    alert: Alert,
    priority: Option<&str>,
) -> Result<(), DbErr> {
    let mut told = ActiveModel {
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    if alert.is_missed {
        told.sla_breached_at = Set(Some(now()));
    } else {
        told.sla_warned_at = Set(Some(now()));
    }
    if let Some(priority) = priority {
        told.priority = Set(priority.to_string());
    }
    Entity::update_many()
        .set(told)
        .filter(Column::Id.eq(ticket.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}
