//! What the tickets hear of Discord: the messages written in them, their channels and threads
//! removed by hand, the members who leave, the places that come free.
//!
//! All but the departures are heard even where the module is off: a ticket may live on the
//! server of the staff, which needn't run it. The server it was opened on is asked instead.
// Bot: tickets.module.ts. Its listeners asked the server where it happened, and looked for a
// ticket whose row carried that one: nothing was followed on the server of the staff.
mod departures;
mod messages;
mod orphans;
mod places_freed;
mod relay;
mod taken_by_answering;
mod turns;

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::module::{Listener, Task};
use entities_support::ticket::{Model, TicketStatus};

pub const MESSAGES: Listener = Listener::to(
    &[EventType::MessageCreate],
    Intents::GUILD_MESSAGES
        .union(Intents::DIRECT_MESSAGES)
        .union(Intents::MESSAGE_CONTENT),
    |heard| Box::pin(messages::on_message(heard)),
)
.even_when_off();

pub const PLACES_REMOVED: Listener = Listener::to(
    &[EventType::ChannelDelete, EventType::ThreadDelete],
    Intents::GUILDS,
    |heard| Box::pin(orphans::on_place_removed(heard)),
)
.even_when_off();

pub const PLACES_FREED: Listener = Listener::to(
    &[
        EventType::ChannelDelete,
        EventType::ThreadDelete,
        EventType::ThreadUpdate,
    ],
    Intents::GUILDS,
    |heard| Box::pin(places_freed::on_place_freed(heard)),
)
.even_when_off();

pub const DEPARTURES: Listener = Listener::to(
    &[EventType::MemberRemove],
    Intents::GUILD_MEMBERS,
    |heard| Box::pin(departures::on_member_gone(heard)),
);

pub const QUEUE: Task = Task {
    name: "ticket-queue",
    times: "*/2 * * * *",
    run: |engine| Box::pin(places_freed::try_all_again(engine)),
};

/// Whether the ticket is open, taken by someone or not.
fn is_under_way(ticket: &Model) -> bool {
    matches!(ticket.status, TicketStatus::Open | TicketStatus::Claimed)
}
