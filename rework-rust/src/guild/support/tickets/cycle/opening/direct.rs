//! A ticket asked for in private messages, with `/ticket open`. It has no type: neither the
//! hours, nor the approval, nor the roles of a type hold it, and nobody is given it.
// Bot: ticketService.ts, `handleDmDirectTicket`.
use runique::prelude::*;

use super::{
    by_member::{NotLetIn, one_at_a_time},
    capacity::NotMade,
    in_private::{self, Telling},
    kept_out,
    order::{Order, follow},
    queue,
};
use crate::{
    cycle::{
        Actor, NotDone,
        limits::{
            panel_types::{Mode, PanelType, Room},
            quotas::GOING_ON,
        },
        said, said_with,
    },
    records::journal::{self, Event, PRIMARY},
    setup::settings::TicketSettings,
};
use base_discord::server_content::server;
use entities_support::ticket::{self, TicketStatus};
use guild_core::network::data_server_of;

/// Where the oldest ticket of the member on the server `guild_id` stands, `None` when none is
/// going on: they may ask for one in private only then.
pub async fn going_on(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Option<TicketStatus>, DbErr> {
    let data_id = data_server_of(db, guild_id, ticket::Entity).await;
    let ticket = search!(ticket::Entity =>
        GuildId eq data_id, UserId eq user_id, Status in (GOING_ON), asc CreatedAt)
    .first(db)
    .await?;
    Ok(ticket.map(|ticket| ticket.status))
}

/// Stands for the type of such a ticket, named `label`.
fn kind(label: String) -> PanelType {
    let room = Room {
        label,
        category_id: None,
        is_on_staff_server: false,
        staff_server_category_id: None,
    };
    let mut kind = PanelType::of_module("", room).in_mode(Mode::Private.name());
    kind.is_relayed_to_staff_server = true;
    kind
}

/// Opens the ticket; gives what the member is told, in the language of the server. `notice` is
/// what they read before it exists.
// Bot: the member was let go once the notice was read, before their ticket was written: a
// second form opened another one. Whoever knew the identifier of a server could write to its
// staff too.
pub async fn open_direct(
    engine: &AEngine,
    (guild_id, settings): (&str, &TicketSettings),
    user: Actor<'_>,
    (reason, description): (&str, &str),
    notice: impl Future<Output = ()> + Send,
) -> Result<String, NotLetIn> {
    let db = &engine.db;
    let lang = journal::spoken(engine, guild_id).await;
    let known = server::server(guild_id).await?;
    let Some(server) = (*known).as_ref() else {
        return Err(NotLetIn::Told(said(&lang, "y3_ticket_bot_absent")));
    };
    if server::member(guild_id, user.id).await?.is_none() {
        let why = said(&lang, "c7_ticket_open_err_no_guild_found");
        return Err(NotLetIn::Told(why));
    }
    let data_id = data_server_of(db, guild_id, ticket::Entity).await;
    if let Some(entry) = kept_out(db, &data_id, user.id).await? {
        return Err(NotLetIn::KeptOut(Box::new(entry)));
    }
    let _opening = one_at_a_time(guild_id, user.id)?;
    if let Some(status) = going_on(db, guild_id, user.id).await? {
        let key = match status {
            TicketStatus::Pending => "y3_ticket_existing_pending",
            TicketStatus::Queued => "y3_ticket_existing_queued",
            _ => "y3_ticket_existing_open",
        };
        let why = said_with(&lang, key, &[("guild", &server.name)]);
        return Err(NotLetIn::Told(why));
    }
    notice.await;

    let order = Order {
        guild_id,
        data_id: &data_id,
        user,
        kind: &kind(said(&lang, "y3_ticket_dm_direct_label")),
        settings,
        lang: &lang,
        reason,
        description,
        existing: None,
        waits_for_room: true,
    };
    match Box::pin(open(engine, &order, &server.name)).await {
        Ok(told) => Ok(told),
        Err(NotMade::Failed(why)) => Err(why.into()),
        Err(NotMade::Full(full)) => Ok(queue::wait(engine, &order, full).await?.told),
    }
}

async fn open(engine: &AEngine, order: &Order<'_>, server_name: &str) -> Result<String, NotMade> {
    let (relay, staff_guild_id) = in_private::relay_channel(engine, order, false).await?;
    let missing = || NotDone::Refused(said(order.lang, "y3_ticket_no_relay_here"));
    let relay = relay.ok_or_else(missing)?;
    let why = "y3_ticket_dm_direct_reason";
    let (ticket, thread_id) =
        in_private::open_thread(engine, order, (&relay, staff_guild_id), why).await?;
    in_private::tell_staff(order, &ticket, &thread_id, PRIMARY).await?;
    let telling = Telling {
        color: PRIMARY,
        notice: None,
        blocked: "y3_ticket_dm_blocked_desc",
    };
    in_private::tell_opener(order, &ticket, &thread_id, telling).await;

    let log_channel = order.settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, order.lang, &ticket, &order.user, Event::Opened).await;
    follow(engine, order.guild_id, &ticket, false);
    let about = [("guild", server_name)];
    Ok(said_with(order.lang, "y3_ticket_created_on_guild", &about))
}
