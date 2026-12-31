//! A ticket to open, whatever it lives in.
use runique::{prelude::*, sea_orm::IntoActiveModel, translation::Lang};

use super::{capacity::NotMade, in_channel, in_private, in_thread, queue};
use crate::{
    cycle::{
        Actor, NotDone,
        limits::panel_types::{Mode, PanelType},
        staff_work::{auto_assignment, roles::TicketRoles},
        told,
    },
    records::journal::{self, Event},
    setup::settings::TicketSettings,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::short_id;
use base_redis::asked_of_bot::ask;
use entities_support::ticket::{ActiveModel, Model, TicketStatus};
use runique::prelude::serde_json::json;

/// What the bot is asked once a ticket is open: to apply the automatic answers of the
/// tickets, and to ask the questions of its type that wait for an answer.
pub const TICKET_OPENED: &str = "ticket_opened";
/// How long the bot has to say that it follows a ticket: it answers before doing so.
const LONGEST_ANSWER: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub(in crate::cycle) struct Order<'a> {
    /// The server it is asked on.
    pub guild_id: &'a str,
    /// The one of its network that keeps the tickets.
    pub data_id: &'a str,
    pub user: Actor<'a>,
    pub kind: &'a PanelType,
    pub settings: &'a TicketSettings,
    pub lang: &'a Lang,
    pub reason: &'a str,
    pub description: &'a str,
    /// The request the staff accepted: it becomes the ticket.
    pub existing: Option<&'a Model>,
    /// Whether the ticket waits when Discord has no place left.
    pub waits_for_room: bool,
}

/// A ticket opened, or waiting for a place.
pub(in crate::cycle) struct Workspace {
    pub ticket: Model,
    /// What who opened it is told.
    pub told: String,
}

impl Order<'_> {
    /// Opens the ticket where its type says. Without a place left on Discord, it waits:
    /// the bot opens it once there is one.
    // Bot: ticketService.ts, `createTicketWorkspace`.
    pub(in crate::cycle) async fn fulfil(&self, engine: &AEngine) -> Result<Workspace, NotDone> {
        // Each is large: kept apart, they don't add up in who waits for them.
        let made = match self.kind.mode(self.settings) {
            Mode::Private => Box::pin(in_private::open(engine, self)).await,
            Mode::Thread => Box::pin(in_thread::open(engine, self)).await,
            Mode::Channel => Box::pin(in_channel::open(engine, self)).await,
        };
        match made {
            Ok(opened) => Ok(opened),
            Err(NotMade::Failed(why)) => Err(why),
            Err(NotMade::Full(full)) if self.waits_for_room => {
                queue::wait(engine, self, full).await
            }
            Err(NotMade::Full(full)) => Err(queue::without_waiting(engine, self, full).await),
        }
    }

    /// The first role of the staff of the type.
    pub(super) fn staff_role(&self) -> Option<String> {
        let roles = TicketRoles::of(self.settings, Some(&self.kind.id), None);
        roles.staff.into_iter().next()
    }

    pub(super) fn is_locked_until_claim(&self) -> bool {
        self.kind.is_locked_until_claim(self.settings)
    }

    /// The row of the ticket, `status` said: the request already written, or a new one.
    pub(in crate::cycle) fn row(&self, status: TicketStatus) -> ActiveModel {
        let mut row = match self.existing {
            Some(ticket) => ticket.clone().into_active_model(),
            None => ActiveModel {
                id: Set(short_id()),
                guild_id: Set(self.data_id.to_string()),
                origin_guild_id: Set(Some(self.guild_id.to_string())),
                user_id: Set(self.user.id.to_string()),
                ..<ActiveModel as Default>::default()
            },
        };
        let mode = self.kind.mode(self.settings);
        row.status = Set(status);
        row.mode = Set(mode.name().to_string());
        row.ticket_type_id = Set(Some(self.kind.id.clone()).filter(|id| !id.is_empty()));
        row.ticket_type_label =
            Set(Some(self.kind.label.clone()).filter(|label| !label.is_empty()));
        row.staff_role_id = Set(self.staff_role());
        row.category_id = Set(None);
        row.username = Set(self.user.username.to_string());
        row.reason = Set(self.reason.to_string());
        row.description = Set(self.description.to_string());
        row.lock_until_claim = Set(self.is_locked_until_claim());
        row.rejection_reason = Set(None);
        row.queue_scope = Set(None);
        row
    }

    /// Writes the row, a new one or the request it completes.
    pub(in crate::cycle) async fn save(
        &self,
        engine: &AEngine,
        row: ActiveModel,
    ) -> Result<Model, DbErr> {
        if self.existing.is_some() {
            row.update(&engine.db).await
        } else {
            row.insert(&engine.db).await
        }
    }

    /// What follows an opening, once the place is ready: the journal, those who listen
    /// to the tickets, the answers only the bot gives, then who takes it.
    pub(super) async fn finish(
        &self,
        engine: &AEngine,
        ticket: Model,
        told_member: String,
    ) -> Workspace {
        let log_channel = self.settings.ticket_log_channel_id.as_deref();
        journal::tell(log_channel, self.lang, &ticket, &self.user, Event::Opened).await;
        // The questions wait for an answer: nobody could write one under a lock.
        follow(engine, self.guild_id, &ticket, !ticket.lock_until_claim);
        announce(self.guild_id, &BusinessEvent::TicketCreated(told(&ticket)));
        Workspace {
            ticket: auto_assignment::give_to_someone(engine, ticket, self.settings).await,
            told: told_member,
        }
    }
}

/// Leaves to the bot what only it does once a ticket is open: its automatic answers, and the
/// questions of the type when it `asks_questions`. Nobody waits for it.
pub(super) fn follow(engine: &AEngine, guild_id: &str, ticket: &Model, asks_questions: bool) {
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    let about = json!({ "ticketId": ticket.id, "asksQuestions": asks_questions });
    tokio::spawn(async move {
        let asked = ask(
            &engine,
            "tickets",
            TICKET_OPENED,
            &guild_id,
            about,
            LONGEST_ANSWER,
        );
        if let Err(error) = asked.await {
            tracing::warn!(?error, guild_id, "ticket ouvert non suivi par le bot");
        }
    });
}
