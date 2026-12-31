//! A ticket in a private thread, under the channel of the panel.
use runique::prelude::*;

use super::{
    capacity::NotMade,
    first_message::{send_ready_answers, welcome},
    order::{Order, Workspace},
};
use crate::cycle::{
    NotDone,
    channel::{
        notices::lock_notice,
        ticket_channel::{self, cut, lock_thread},
    },
    said, said_with,
    staff_work::roles::{TicketRoles, mentions},
};
use base_discord::{
    requests::messages,
    server_content::{
        channels::Found,
        server,
        threads::{self, NewThread},
    },
};
use entities_support::ticket::{ActiveModel, TicketStatus};

/// A thread without a message is put away after a week.
pub(super) const A_WEEK: Option<u32> = Some(10_080);

pub(super) async fn open(engine: &AEngine, order: &Order<'_>) -> Result<Workspace, NotMade> {
    let settings = order.settings;
    let parents = [&settings.ticket_channel_id, &settings.ticket_log_channel_id];
    let parent = parents.into_iter().flatten().find(|id| !id.is_empty());
    let parent = match parent {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let is_there =
        |channel: &Found| channel.is_text() && channel.guild_id.as_deref() == Some(order.guild_id);
    let missing = || NotDone::Refused(said(order.lang, "y3_ticket_no_thread_channel"));
    let parent = parent.filter(is_there).ok_or_else(missing)?;

    let ticket = order.save(engine, order.row(TicketStatus::Open)).await?;
    let username = order.user.username;
    let name = cut(format!("🎫 {username} - {}", order.reason));
    let thread = NewThread {
        name: &name,
        is_private: true,
        // As Discord does when the bot says nothing.
        is_open_to_invites: true,
        minutes_before_archive: A_WEEK,
    };
    let reason = said_with(order.lang, "y3_ticket_thread_reason", &[("user", username)]);
    let thread_id = threads::open_or_why(&parent.id, parent.kind, &thread, &reason).await;
    let thread_id = thread_id
        .map_err(|refusal| NotMade::by_discord(refusal, order.guild_id, None, Some(&ticket.id)))?;
    ticket_channel::log_failure(
        threads::add_member(&thread_id, order.user.id).await,
        "membre du fil",
    );
    let mut placed: ActiveModel = ticket.into();
    placed.thread_id = Set(Some(thread_id.clone()));
    placed.channel_id = Set(Some(thread_id.clone()));
    let ticket = placed.update(&engine.db).await?;

    let team = TicketRoles::of(settings, Some(&order.kind.id), None);
    let mention = mentions(&team.ping);
    let first = welcome(order, &ticket, team.ping, mention.as_deref());
    let posted = messages::post(&thread_id, &first).await;
    posted.map_err(NotDone::from)?;
    // After the welcome: a locked thread only takes the messages of the moderators.
    if ticket.lock_until_claim {
        let notice = lock_notice(mention.as_deref(), order.lang);
        ticket_channel::post(&thread_id, &notice).await;
        lock_thread(&thread_id, order.lang, true).await;
    }
    let server = server::server(order.guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let server_name = server.map_or(order.guild_id, |server| server.name.as_str());
    send_ready_answers(engine, order, &ticket, &thread_id, server_name).await;

    let key = if ticket.lock_until_claim {
        "y3_ticket_created_locked"
    } else {
        "y3_ticket_created"
    };
    let shown = format!("<#{thread_id}>");
    let told = said_with(order.lang, key, &[("channel", &shown)]);
    Ok(order.finish(engine, ticket, told).await)
}
