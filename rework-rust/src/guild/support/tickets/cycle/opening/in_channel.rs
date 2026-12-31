//! A ticket in a channel of its own, on the server or on the one of its staff.
use std::sync::Arc;

use runique::prelude::*;

use super::{
    capacity::NotMade,
    first_message::{send_ready_answers, welcome},
    order::{Order, Workspace},
    staff_server,
};
use crate::cycle::{
    NotDone,
    channel::{
        notices::lock_notice,
        ticket_channel::{self, cut},
    },
    said_with,
    staff_work::roles::{TicketRoles, access_roles, mentions},
};
use base_discord::{
    requests::{changes::Target, messages},
    rights::permissions::{
        ATTACH_FILES, EMBED_LINKS, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL,
    },
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        server::{self, Server, kind},
    },
};
use base_writing::sent_values::cut_text;
use entities_support::ticket::TicketStatus;

const LONGEST_TOPIC: usize = 1024;

/// Where the channel goes.
struct Place {
    server: Arc<Option<Server>>,
    guild_id: String,
    category_id: Option<String>,
    is_of_staff: bool,
    /// The role of the staff there, when none of the type exists on their server.
    staff_role: Option<String>,
}

pub(super) async fn open(engine: &AEngine, order: &Order<'_>) -> Result<Workspace, NotMade> {
    let place = place(engine, order).await?;
    let missing = || NotDone::Failed("serveur Discord introuvable".to_string());
    let server = (*place.server).as_ref().ok_or_else(missing)?;
    let is_there = |id: &&String| server.roles.iter().any(|role| role.id == **id);

    // The roles of the main server aren't on the one of the staff.
    let type_id = Some(order.kind.id.as_str());
    let team = TicketRoles::of(order.settings, type_id, None);
    let staff_role = team.staff.iter().find(is_there).cloned();
    let staff_role = staff_role.or_else(|| place.staff_role.clone().filter(|id| is_there(&id)));
    let mut access = access_roles(order.settings, type_id, staff_role.as_deref());
    access.retain(|id| is_there(&id));
    let mut ping: Vec<String> = team.ping.iter().filter(is_there).cloned().collect();
    if ping.is_empty() {
        ping.extend(staff_role.clone());
    }

    let bot_id = server::bot_id().await.map_err(NotDone::from)?;
    let is_locked = order.is_locked_until_claim();
    let reads = VIEW_CHANNEL | READ_MESSAGE_HISTORY | EMBED_LINKS | ATTACH_FILES;
    // Refused, not left out: the category could allow it.
    let (allow, deny) = if is_locked {
        (reads, SEND_MESSAGES)
    } else {
        (reads | SEND_MESSAGES, 0)
    };
    let mut rules = vec![
        NewRule::new(Target::Role(&place.guild_id), 0, VIEW_CHANNEL),
        NewRule::new(Target::Member(order.user.id), allow, deny),
        // Bot: had no rule of its own. Unless it administers the server, it was kept out of
        // the channel it had just made, and couldn't write the welcome.
        NewRule::new(Target::Member(&bot_id), reads | SEND_MESSAGES, 0),
    ];
    rules.extend(
        access
            .iter()
            .map(|id| NewRule::new(Target::Role(id), allow, deny)),
    );

    let category = place
        .category_id
        .as_deref()
        .and_then(|id| server.channel(id));
    let category = category.filter(|category| category.kind == kind::CATEGORY);
    let category_id = category.map(|category| category.id.clone());
    let about = [("user", order.user.username), ("reason", order.reason)];
    let topic = said_with(order.lang, "y3_ticket_channel_topic", &about);
    let made = ChannelSettings {
        name: Some(match &order.kind.channel_name {
            Some(name) => cut(name.clone()),
            None => name_of(order.user.username),
        }),
        kind: Some(kind::TEXT),
        topic: Some(cut_text(&topic, LONGEST_TOPIC).to_string()),
        parent_id: category_id.clone(),
        rules: Some(rules),
        ..ChannelSettings::default()
    };
    let made = channel_changes::create_or_why(&place.guild_id, &made, "").await;
    let channel = made.map_err(|refusal| {
        let known = order.existing.map(|ticket| ticket.id.as_str());
        NotMade::by_discord(refusal, &place.guild_id, category_id.as_deref(), known)
    })?;

    let mut row = order.row(TicketStatus::Open);
    row.channel_id = Set(Some(channel.id.clone()));
    row.staff_role_id = Set(staff_role);
    row.category_id = Set(place.category_id.clone());
    row.staff_server_guild_id = Set(place.is_of_staff.then(|| place.guild_id.clone()));
    let ticket = match order.save(engine, row).await {
        Ok(ticket) => ticket,
        Err(error) => {
            // Bot: left the channel there, a ticket for nobody.
            let removed = channel_changes::remove(&channel.id, "").await;
            ticket_channel::log_failure(removed, "salon sans ticket");
            return Err(error.into());
        }
    };

    let mention = mentions(&ping);
    let first = welcome(order, &ticket, ping, mention.as_deref());
    let posted = messages::post(&channel.id, &first).await;
    posted.map_err(NotDone::from)?;
    if is_locked {
        let notice = lock_notice(mention.as_deref(), order.lang);
        ticket_channel::post(&channel.id, &notice).await;
    }
    send_ready_answers(engine, order, &ticket, &channel.id, &server.name).await;

    // A mention doesn't lead to another server.
    let shown = if place.is_of_staff {
        format!(
            "https://discord.com/channels/{}/{}",
            place.guild_id, channel.id
        )
    } else {
        format!("<#{}>", channel.id)
    };
    let key = if is_locked {
        "y3_ticket_created_locked"
    } else {
        "y3_ticket_created_success"
    };
    let told = said_with(order.lang, key, &[("channel", &shown)]);
    Ok(order.finish(engine, ticket, told).await)
}

/// The server and the category of the channel. A type kept for the server of the staff
/// opens on the main one when there is none, or when the bot isn't in it.
async fn place(engine: &AEngine, order: &Order<'_>) -> Result<Place, NotMade> {
    let kind = order.kind;
    if kind.is_on_staff_server {
        let link = staff_server::link(&engine.db, order.guild_id).await?;
        if let Some(link) = link {
            let server = staff_server::known(&link).await.map_err(NotDone::from)?;
            if server.is_some() {
                return Ok(Place {
                    server,
                    guild_id: link.staff_guild_id,
                    category_id: kind.staff_server_category_id.clone(),
                    is_of_staff: true,
                    staff_role: link.simple_staff_role_id,
                });
            }
        }
        tracing::warn!(
            guild_id = order.guild_id,
            "ticket interne sans serveur du staff"
        );
    }
    let category_id = kind.category_id.clone();
    let category_id = category_id.or_else(|| order.settings.ticket_category_id.clone());
    let server = server::server(order.guild_id).await;
    Ok(Place {
        server: server.map_err(NotDone::from)?,
        guild_id: order.guild_id.to_string(),
        category_id: category_id.filter(|id| !id.is_empty()),
        is_of_staff: false,
        staff_role: None,
    })
}

/// The name of the channel of who opened the ticket.
fn name_of(username: &str) -> String {
    let name = username.chars().filter(char::is_ascii_alphanumeric);
    let name = name.collect::<String>().to_lowercase();
    cut(match name.as_str() {
        "" => "ticket-membre".to_string(),
        name => format!("ticket-{name}"),
    })
}
