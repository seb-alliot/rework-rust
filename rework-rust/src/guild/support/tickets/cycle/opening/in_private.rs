//! A ticket through private messages: the staff answers in a thread, whose messages the
//! bot carries to the member.
use runique::prelude::*;

use super::{
    capacity::NotMade,
    in_thread::A_WEEK,
    order::{Order, Workspace},
    staff_server,
};
use crate::{
    cycle::{
        NotDone,
        channel::ticket_channel::{self, cut},
        embed, failure,
        limits::{panel_types::colour, support_hours},
        said, said_with,
        staff_work::{
            buttons::staff_buttons,
            roles::{TicketRoles, mentions},
        },
        tell_member,
    },
    records::journal::message_footer,
};
use base_discord::{
    requests::messages::{self, Embed, Mentions, Message},
    server_content::{
        channels::Found,
        server::{self, kind},
        threads::{self, NewThread},
    },
};
use entities_support::ticket::{ActiveModel, Model, TicketStatus};

pub(super) async fn open(engine: &AEngine, order: &Order<'_>) -> Result<Workspace, NotMade> {
    let (relay, staff_guild_id) = relay_channel(engine, order, true).await?;
    let missing = || NotDone::Refused(said(order.lang, "y3_ticket_no_relay_channel"));
    let relay = relay.ok_or_else(missing)?;
    let why = "y3_ticket_dm_thread_reason";
    let (ticket, thread_id) = open_thread(engine, order, (&relay, staff_guild_id), why).await?;

    let color = colour(&order.settings.ticket_welcome_color);
    tell_staff(order, &ticket, &thread_id, color).await?;
    let telling = Telling {
        color,
        notice: support_hours::notice(order.settings, order.lang),
        blocked: "y3_ticket_dm_blocked_mode",
    };
    tell_opener(order, &ticket, &thread_id, telling).await;
    let told = said(order.lang, "y3_ticket_created_dm");
    Ok(order.finish(engine, ticket, told).await)
}

/// Writes the ticket, then opens the thread of the staff under `relay`; `why` names the text
/// the audit log of Discord keeps.
pub(super) async fn open_thread(
    engine: &AEngine,
    order: &Order<'_>,
    (relay, staff_guild_id): (&Found, Option<String>),
    why: &str,
) -> Result<(Model, String), NotMade> {
    let lang = order.lang;
    let is_anonymous = order.kind.is_anonymous;
    let mut row = order.row(TicketStatus::Open);
    row.is_anonymous = Set(is_anonymous);
    row.staff_server_guild_id = Set(staff_guild_id);
    let ticket = order.save(engine, row).await?;

    let anonymous = said(lang, "y3_ticket_anonymous_member");
    let (name, shown) = if is_anonymous {
        let about = [("reason", order.reason)];
        let name = said_with(lang, "y3_ticket_anonymous_thread", &about);
        (name, anonymous.as_str())
    } else {
        let username = order.user.username;
        (format!("🎫 {username} - {}", order.reason), username)
    };
    let name = cut(name);
    let thread = NewThread {
        name: &name,
        minutes_before_archive: A_WEEK,
        ..NewThread::default()
    };
    let reason = said_with(lang, why, &[("user", shown)]);
    let thread_id = threads::open_or_why(&relay.id, relay.kind, &thread, &reason).await;
    let thread_id = thread_id.map_err(|refusal| {
        let guild_id = relay.guild_id.as_deref().unwrap_or(order.guild_id);
        NotMade::by_discord(refusal, guild_id, None, Some(&ticket.id))
    })?;
    let mut placed: ActiveModel = ticket.into();
    placed.thread_id = Set(Some(thread_id.clone()));
    Ok((placed.update(&engine.db).await?, thread_id))
}

/// Where the staff answers, and its server when it is another one. There, `takes_any` channel
/// named after the tickets when none is chosen.
pub(super) async fn relay_channel(
    engine: &AEngine,
    order: &Order<'_>,
    takes_any: bool,
) -> Result<(Option<Found>, Option<String>), NotMade> {
    let mut staff_guild_id = None;
    if order.kind.is_relayed_to_staff_server
        && let Some(link) = staff_server::link(&engine.db, order.guild_id).await?
    {
        let server = staff_server::known(&link).await.map_err(NotDone::from)?;
        if let Some(server) = (*server).as_ref() {
            let is_text = |channel: &&server::Channel| channel.kind == kind::TEXT;
            let chosen = link.staff_log_channel_id.as_deref();
            let chosen = chosen.and_then(|id| server.channel(id)).filter(is_text);
            let mut channels = server.channels.iter().filter(is_text);
            let named = |one: &&server::Channel| takes_any && one.name.contains("ticket");
            let chosen = chosen.or_else(|| channels.find(named));
            if let Some(chosen) = chosen
                && let Some(found) = ticket_channel::read(&chosen.id).await
            {
                return Ok((Some(found), Some(link.staff_guild_id)));
            }
        }
        staff_guild_id = Some(link.staff_guild_id);
    }

    let settings = order.settings;
    let chosen = [
        &settings.ticket_dm_relay_channel_id,
        &settings.ticket_log_channel_id,
    ];
    let chosen = chosen.into_iter().flatten().find(|id| !id.is_empty());
    let relay = match chosen {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let is_there =
        |channel: &Found| channel.is_text() && channel.guild_id.as_deref() == Some(order.guild_id);
    Ok((relay.filter(is_there), staff_guild_id))
}

/// Tells the staff who asks and what, in the thread.
pub(super) async fn tell_staff(
    order: &Order<'_>,
    ticket: &Model,
    thread_id: &str,
    color: u32,
) -> Result<(), NotDone> {
    let lang = order.lang;
    let about = [("reason", order.reason), ("description", order.description)];
    let creator = if ticket.is_anonymous {
        said(lang, "y3_ticket_creator_anonymous")
    } else {
        let user = [("id", order.user.id), ("user", order.user.username)];
        said_with(lang, "y3_ticket_creator", &user)
    };
    let body = said_with(lang, "y3_ticket_dm_staff_body", &about);
    let label = [("type", order.kind.label.as_str())];
    let told = Embed {
        footer: Some(message_footer(&ticket.id)),
        ..embed(
            said_with(lang, "y3_ticket_new_dm_ticket_title", &label),
            format!("{creator}\n{body}"),
            color,
        )
    };
    let ping = TicketRoles::of(order.settings, Some(&order.kind.id), None).ping;
    if let Some(mention) = mentions(&ping) {
        let mention = Message::text(mention).notifying(Mentions::Only {
            users: Vec::new(),
            roles: ping,
        });
        messages::post(thread_id, &mention).await?;
    }
    let buttons = staff_buttons(&ticket.id, lang, Some("claim"));
    let message = Message::embed(told).with_components(vec![buttons]);
    messages::post(thread_id, &message).await?;
    Ok(())
}

/// How the member is told of their ticket.
pub(super) struct Telling {
    pub color: u32,
    /// Added when the support is closed.
    pub notice: Option<String>,
    /// Names the text the staff reads when they can't be written to.
    pub blocked: &'static str,
}

/// Tells the member to answer in private; the staff knows when they can't be written to.
pub(super) async fn tell_opener(
    order: &Order<'_>,
    ticket: &Model,
    thread_id: &str,
    telling: Telling,
) {
    let lang = order.lang;
    let server = server::server(order.guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let name = server.map_or(order.guild_id, |server| server.name.as_str());
    let about = [("reason", order.reason), ("description", order.description)];
    let mut body = said_with(lang, "y3_ticket_dm_opened_body", &about);
    if let Some(notice) = telling.notice {
        body.push_str("\n\n");
        body.push_str(&notice);
    }
    let told = Embed {
        footer: Some(message_footer(&ticket.id)),
        ..embed(
            said_with(lang, "y3_ticket_dm_opened_title", &[("guild", name)]),
            body,
            telling.color,
        )
    };
    let sent = tell_member(order.guild_id, lang, order.user.id, Message::embed(told)).await;
    if let Err(refusal) = sent {
        tracing::warn!(
            why = refusal.in_full(),
            "ouverture d'un ticket non dite en privé"
        );
        let blocked = failure(
            said(lang, "y3_ticket_dm_blocked_title"),
            said_with(lang, telling.blocked, &[("id", order.user.id)]),
        );
        ticket_channel::post(thread_id, &Message::embed(blocked.await)).await;
    }
}
