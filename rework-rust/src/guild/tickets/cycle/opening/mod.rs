//! Opening a ticket for a member who isn't in front of Discord: from the website of the
//! server, by another module, or once the staff accepted the request.
// Bot: ticketActionsService.ts, `openTicketForUser`; ticketService.ts,
// `createTicketWorkspace`.
mod capacity;
mod first_message;
mod in_channel;
mod in_private;
mod in_thread;
mod order;
mod queue;
mod staff_server;

use runique::prelude::*;

use super::{
    Actor, NotDone,
    panel_types::{PanelType, Room},
    quotas::{OverQuota, over_quota},
    review,
    roles::TicketRoles,
    said, settings_of, support_hours,
};
use crate::{records::journal, setup::settings::TicketSettings};
use base_database::db::now;
use base_discord::server_content::server;
use entities_support::{
    ticket::{self, Model},
    ticket_blacklist as kept_out,
};
use guild_core::{network::data_server_of, provisioning::UnderWay};
pub(super) use order::{Order, Workspace};

/// Why no ticket was opened for the member.
#[derive(Debug)]
pub enum NotOpened {
    /// The staff keeps them out, with its reason when it wrote one.
    KeptOut(Option<String>),
    /// All their places are taken, or they opened one too recently.
    Quota,
    /// A request of theirs still waits for the staff.
    Pending,
    /// Another one is being opened for them right now.
    Busy,
    /// With a text written for them, when there is one.
    Failed(Option<String>),
}

/// What the member asks.
pub struct Wanted<'a> {
    /// The first type of the server when there is no such one.
    pub type_id: Option<&'a str>,
    pub subject: &'a str,
    pub description: &'a str,
}

/// Opens a ticket for the member, by the same rules as the button of Discord; gives its
/// identifier. It may wait for the staff, or for a place.
pub async fn open_for(
    engine: &AEngine,
    guild_id: &str,
    user: Actor<'_>,
    wanted: Wanted<'_>,
) -> Result<String, NotOpened> {
    match opened_for(engine, guild_id, user, wanted).await {
        Ok(opened) => opened,
        Err(NotDone::Refused(why)) => Err(NotOpened::Failed(Some(why))),
        Err(NotDone::Failed(why)) => {
            tracing::error!(%why, guild_id, "ouverture d'un ticket impossible");
            Err(NotOpened::Failed(None))
        }
    }
}

/// Why the server opens no ticket now, when it refuses them out of hours: to tell before
/// [`open_for`], which doesn't look at the clock.
pub async fn refused_now(engine: &AEngine, guild_id: &str) -> Result<Option<String>, DbErr> {
    let Some(settings) = TicketSettings::of(&engine.db, guild_id).await? else {
        return Ok(None);
    };
    let lang = journal::spoken(engine, guild_id).await;
    Ok(support_hours::refusal(&settings, &lang))
}

async fn opened_for(
    engine: &AEngine,
    guild_id: &str,
    user: Actor<'_>,
    wanted: Wanted<'_>,
) -> Result<Result<String, NotOpened>, NotDone> {
    let db = &engine.db;
    let lang = journal::spoken(engine, guild_id).await;
    let settings = settings_of(engine, guild_id, &lang, "y3_ticket_no_config").await?;
    let data_id = data_server_of(db, guild_id, kept_out::Entity).await;
    if let Some(entry) = kept_out(db, &data_id, user.id).await? {
        return Ok(Err(NotOpened::KeptOut(entry.reason)));
    }

    let Some(kind) = PanelType::chosen(&settings, wanted.type_id, &lang) else {
        return Ok(Err(NotOpened::Failed(None)));
    };
    let member = server::member(guild_id, user.id).await?;
    let roles = (*member)
        .as_ref()
        .into_iter()
        .flat_map(|one| one.role_ids());
    if !TicketRoles::of(&settings, Some(&kind.id), None).may_open(roles) {
        let why = said(&lang, "y3_ticket_opener_refusal");
        return Ok(Err(NotOpened::Failed(Some(why))));
    }
    match over_quota(db, &data_id, user.id, &settings, &kind).await? {
        Some(OverQuota::Pending) => return Ok(Err(NotOpened::Pending)),
        Some(OverQuota::Full) => return Ok(Err(NotOpened::Quota)),
        None => {}
    }

    // The rules above only see a ticket once it is written: a second click would open
    // another one meanwhile.
    let Some(_opening) = UnderWay::start(&format!("ticket:{guild_id}:{}", user.id)) else {
        return Ok(Err(NotOpened::Busy));
    };
    let order = Order {
        guild_id,
        data_id: &data_id,
        user,
        kind: &kind,
        settings: &settings,
        lang: &lang,
        reason: wanted.subject,
        description: wanted.description,
        existing: None,
        waits_for_room: true,
    };
    let ticket = if kind.is_reviewed(&settings) {
        review::ask(engine, &order).await?
    } else {
        order.fulfil(engine).await?.ticket
    };
    Ok(Ok(ticket.id))
}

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

/// Why the member may not open any ticket. An entry that ended is removed on the way:
/// the list the staff reads would fill up with them.
// Bot: ticketService.ts, `findActiveTicketBlacklist`.
async fn kept_out(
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
