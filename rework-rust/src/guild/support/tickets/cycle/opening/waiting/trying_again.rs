//! One ticket that waits, tried again.
// Bot: ticketQueueService.ts, `retryQueuedTicket` and `queuedTicketType`.
use runique::{prelude::*, translation::Lang};

use crate::{
    cycle::{
        Actor, NotDone,
        limits::panel_types::{Mode, PanelType, Room},
        opening::order::{Order, Workspace},
        said, said_with,
    },
    setup::settings::TicketSettings,
};
use base_database::db::now;
use base_discord::server_content::server::{self, Server};
use entities_support::ticket::{ActiveModel, Column, Entity, Model, TicketStatus};
use member_notifications::{
    kinds::TICKET_UPDATE,
    sending::{Notice, Severity, Ways, send_or_log},
};

/// What became of a ticket tried again.
pub(super) enum Outcome {
    Opened,
    /// This limit is still reached.
    StillFull(Option<String>),
    /// Its member left.
    Refused,
    /// It is tried again at the next pass.
    Later,
}

/// The server whose tickets are tried again.
pub(super) struct Queue<'a> {
    pub engine: &'a AEngine,
    pub guild_id: &'a str,
    pub server: &'a Server,
    pub settings: &'a TicketSettings,
    pub lang: &'a Lang,
}

impl Queue<'_> {
    pub(super) async fn try_again(&self, ticket_id: &str) -> Result<Outcome, DbErr> {
        let db = &self.engine.db;
        // Those before it took their time: it may be closed or deleted since.
        let ticket = search!(Entity => Id eq ticket_id, Status eq TicketStatus::Queued)
            .first(db)
            .await?;
        let Some(ticket) = ticket else {
            return Ok(Outcome::Later);
        };
        let member = match server::ask_member(self.guild_id, &ticket.user_id).await {
            Ok(Some(member)) => member,
            Ok(None) => {
                self.refuse(&ticket).await?;
                return Ok(Outcome::Refused);
            }
            Err(error) => {
                tracing::warn!(%error, ticket_id, "membre d'un ticket en attente illisible");
                return Ok(Outcome::Later);
            }
        };
        let workspace = match self.open(&ticket, &member.user.username).await {
            Ok(workspace) => workspace,
            Err(why) => {
                tracing::error!(%why, ticket_id, "ticket en attente non ouvert");
                self.put_back(ticket_id).await?;
                return Ok(Outcome::Later);
            }
        };
        if workspace.ticket.status == TicketStatus::Queued {
            return Ok(Outcome::StillFull(workspace.ticket.queue_scope));
        }
        tracing::info!(ticket_id, "ticket sorti de la file d'attente");
        // In private messages, they were told by the ticket itself.
        if ticket.mode != Mode::Private.name() {
            self.tell_member(&ticket.user_id, &workspace.told).await;
        }
        Ok(Outcome::Opened)
    }

    async fn open(&self, ticket: &Model, username: &str) -> Result<Workspace, NotDone> {
        let missing = || NotDone::Failed("serveur sans type de ticket".to_string());
        let order = Order {
            guild_id: self.guild_id,
            data_id: &ticket.guild_id,
            user: Actor {
                id: &ticket.user_id,
                username,
            },
            kind: &kind_of(ticket, self.settings, self.lang).ok_or_else(missing)?,
            settings: self.settings,
            lang: self.lang,
            reason: &ticket.reason,
            description: &ticket.description,
            existing: Some(ticket),
            waits_for_room: true,
        };
        order.fulfil(self.engine).await
    }

    /// The member left while waiting: a channel would serve nobody.
    async fn refuse(&self, ticket: &Model) -> Result<(), DbErr> {
        let refused = ActiveModel {
            status: Set(TicketStatus::Rejected),
            rejection_reason: Set(Some(said(self.lang, "y3_ticket_queue_member_left"))),
            queue_scope: Set(None),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        };
        Entity::update_many()
            .set(refused)
            .filter(Column::Id.eq(ticket.id.as_str()))
            .filter(Column::Status.eq(TicketStatus::Queued))
            .exec(&self.engine.db)
            .await?;
        Ok(())
    }

    /// Some are written as open before their thread is made: without one, the ticket waits
    /// again rather than stay open with no place to write in.
    async fn put_back(&self, ticket_id: &str) -> Result<(), DbErr> {
        let queued = ActiveModel {
            status: Set(TicketStatus::Queued),
            updated_at: Set(now()),
            ..<ActiveModel as Default>::default()
        };
        Entity::update_many()
            .set(queued)
            .filter(Column::Id.eq(ticket_id))
            .filter(Column::Status.eq(TicketStatus::Open))
            .filter(Column::ChannelId.is_null())
            .filter(Column::ThreadId.is_null())
            .exec(&self.engine.db)
            .await?;
        Ok(())
    }

    async fn tell_member(&self, user_id: &str, told: &str) {
        let name = [("guild", self.server.name.as_str())];
        let body = said_with(self.lang, "y3_ticket_queue_opened_body", &name);
        let notice = Notice {
            guild_id: self.guild_id,
            user_id,
            kind: &TICKET_UPDATE,
            title: &said(self.lang, "y3_ticket_queue_opened_title"),
            message: &format!("{body}\n\n{told}"),
            severity: Severity::Success,
            link: None,
            actor_id: None,
            data: None,
        };
        send_or_log(&self.engine.db, notice, Ways::default()).await;
    }
}

/// The type the ticket was asked with, in the mode of that day: the settings may have changed
/// while it waited. One asked in private messages has no type.
fn kind_of(ticket: &Model, settings: &TicketSettings, lang: &Lang) -> Option<PanelType> {
    let type_id = ticket.ticket_type_id.as_deref();
    let type_id = type_id.filter(|id| !id.is_empty());
    let kind = if type_id.is_none() && ticket.mode == Mode::Private.name() {
        let label = ticket.ticket_type_label.clone();
        let room = Room {
            label: label.unwrap_or_else(|| said(lang, "y3_ticket_dm_direct_label")),
            category_id: None,
            is_on_staff_server: false,
            staff_server_category_id: None,
        };
        let mut direct = PanelType::of_module("", room);
        direct.is_relayed_to_staff_server = ticket.staff_server_guild_id.is_some();
        direct
    } else {
        PanelType::chosen(settings, type_id, lang)?
    };
    Some(kind.in_mode(&ticket.mode))
}
