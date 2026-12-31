//! Opening a ticket: for a member who asks for one, by another module, or once the staff
//! accepted the request.
// Bot: ticketActionsService.ts, `openTicketForUser`; ticketService.ts,
// `createTicketWorkspace`.
mod by_member;
mod capacity;
mod direct;
mod first_message;
mod in_channel;
mod in_private;
mod in_thread;
mod order;
mod queue;
mod staff_server;
pub mod waiting;

use runique::prelude::*;

use super::{Actor, NotDone, said, settings_of};
use crate::{
    cycle::limits::panel_types::{PanelType, Room},
    records::journal,
};
use base_database::db::now;
use entities_support::{
    ticket::{self, Model},
    ticket_blacklist as kept_out,
};
use guild_core::network::data_server_of;

pub use by_member::{NotLetIn, NotOpened, Wanted, open_for, open_on_discord, refused_now};
pub use direct::{going_on, open_direct};
pub use order::TICKET_OPENED;
pub(super) use order::{Order, Workspace};

/// Opens a ticket of the first type of the server, whatever the member may open.
// Bot: tagAutomodService.ts, `openTagTicket`.
pub async fn open_usual(
    engine: &AEngine,
    guild_id: &str,
    user: Actor<'_>,
    (reason, description): (&str, &str),
) -> Result<Model, NotDone> {
    open_as(engine, guild_id, user, None, (reason, description)).await
}

/// Opens a channel for another module, at once or not at all: the ticket never waits for
/// a place. `id` names its type.
// Bot: recruitmentService.ts, `openStepTicket`.
pub async fn open_room(
    engine: &AEngine,
    guild_id: &str,
    user: Actor<'_>,
    (id, room): (&str, Room),
    (reason, description): (&str, &str),
) -> Result<Model, NotDone> {
    let kind = PanelType::of_module(id, room);
    open_as(engine, guild_id, user, Some(kind), (reason, description)).await
}

/// The ticket an automation asks for.
#[derive(Clone, Copy)]
pub struct Automated<'a> {
    /// The identifier of its type or its name; empty, the ticket has none.
    pub type_id: &'a str,
    /// Empty for the usual one.
    pub channel_name: &'a str,
    pub subject: &'a str,
}

/// Opens a ticket for an automation, at once or not at all, whatever the member may open.
// Bot: effects.ts, `createTicketChannel`: made apart from the other tickets, it was told to
// nobody and had no button.
pub async fn open_by_automation(
    engine: &AEngine,
    guild_id: &str,
    user: Actor<'_>,
    asked: Automated<'_>,
) -> Result<Model, NotDone> {
    let lang = journal::spoken(engine, guild_id).await;
    let settings = settings_of(engine, guild_id, &lang, "y3_ticket_no_config").await?;
    let name = match asked.channel_name.trim() {
        "" => format!("ticket-{}", user.username),
        name => name.to_string(),
    };
    let wanted = asked.type_id.trim();
    let kind = PanelType::of_automation(&settings, wanted, name, &lang)
        .ok_or_else(|| NotDone::Refused(format!("type de ticket « {wanted} » introuvable")))?;
    let description = said(&lang, "x6_wf_ticket_description");
    let texts = (asked.subject, description.as_str());
    open_as(engine, guild_id, user, Some(kind), texts).await
}

/// `own` is the type of another module, which can't wait.
async fn open_as(
    engine: &AEngine,
    guild_id: &str,
    user: Actor<'_>,
    own: Option<PanelType>,
    (reason, description): (&str, &str),
) -> Result<Model, NotDone> {
    let lang = journal::spoken(engine, guild_id).await;
    let settings = settings_of(engine, guild_id, &lang, "y3_ticket_no_config").await?;
    let waits_for_room = own.is_none();
    let kind = own.or_else(|| PanelType::chosen(&settings, None, &lang));
    let missing = || NotDone::Failed("serveur sans type de ticket".to_string());
    let data_id = data_server_of(&engine.db, guild_id, ticket::Entity).await;
    let order = Order {
        guild_id,
        data_id: &data_id,
        user,
        kind: &kind.ok_or_else(missing)?,
        settings: &settings,
        lang: &lang,
        reason,
        description,
        existing: None,
        waits_for_room,
    };
    Ok(order.fulfil(engine).await?.ticket)
}

/// Why the member may not open any ticket; `data_id` is the server whose rows are used. An
/// entry that ended is removed on the way: the list the staff reads would fill up with them.
// Bot: ticketService.ts, `findActiveTicketBlacklist`.
pub async fn kept_out(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Option<kept_out::Model>, DbErr> {
    let entry = search!(kept_out::Entity => GuildId eq data_id, UserId eq user_id)
        .first(db)
        .await?;
    match entry {
        Some(entry) if entry.expires_at.is_some_and(|end| end <= now()) => {
            entry.delete(db).await?;
            Ok(None)
        }
        entry => Ok(entry),
    }
}
