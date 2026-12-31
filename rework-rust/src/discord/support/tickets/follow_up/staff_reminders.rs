//! Reminding the staff of a member who waits for their answer: who has the ticket, else its
//! role. In the ticket, in a channel of the staff, or in the notifications of each.
// Bot: ticketStaffReminder.ts.
use runique::{prelude::*, sea_orm::Condition, translation::Lang};
use sea_query::ExprTrait;

use super::{Followed, absent_among, followed, holder};
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Mentions, Message},
    server_content::{channels::Found, server},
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
    quality::service_alerts::waits_since,
    records::journal,
    setup::settings::TicketSettings,
};
use member_notifications::{
    kinds::TICKET_STAFF_REMINDER,
    sending::{Notice, Severity, Ways, send_to_each},
};

/// How many members of a role are notified at the most.
const MOST_NOTIFIED: usize = 25;

/// A member who waits, and who is reminded of it.
struct Wait<'a> {
    guild_id: &'a str,
    settings: &'a TicketSettings,
    lang: Lang,
    ticket: &'a Model,
    since: NaiveDateTime,
    /// Who has the ticket, unless they are absent.
    holder: Option<&'a str>,
    roles: TicketRoles,
}

pub(super) async fn remind_staff(engine: &AEngine) -> Result<(), DbErr> {
    let db = &engine.db;
    let asked = Condition::all().add(guild::Column::TicketStaffReminderEnabled.eq(true));
    let wanted = Condition::all().add(pauses::not_paused());
    for server in followed(engine, asked, wanted).await? {
        let Followed {
            guild_id,
            settings,
            tickets,
        } = &server;
        let minutes = settings.ticket_staff_reminder_minutes;
        let now = now();
        let due: Vec<(&Model, NaiveDateTime)> = tickets
            .iter()
            .filter_map(|ticket| Some((ticket, waits_since(ticket, minutes, now)?)))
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
        for (ticket, since) in due {
            let wait = Wait {
                guild_id,
                settings,
                lang,
                ticket,
                since,
                holder: holder(ticket).filter(|id| !absent.contains(*id)),
                roles: TicketRoles::of(
                    settings,
                    ticket.ticket_type_id.as_deref(),
                    ticket.staff_role_id.as_deref(),
                ),
            };
            if wait.tell(db).await {
                note_reminder(db, ticket).await?;
            }
        }
    }
    Ok(())
}

impl Wait<'_> {
    /// Whether somebody was told.
    async fn tell(&self, db: &ADb) -> bool {
        let Some(own_channel) = ticket_channel::place_of(self.ticket) else {
            return false;
        };
        if self.settings.ticket_staff_reminder_target == "DASHBOARD" {
            return self.notify(db).await;
        }
        self.post(own_channel).await
    }

    async fn post(&self, own_channel: &str) -> bool {
        let settings = self.settings;
        let chosen = settings.ticket_staff_reminder_channel_id.as_deref();
        let chosen = chosen
            .filter(|id| settings.ticket_staff_reminder_target == "CHANNEL" && !id.is_empty());
        // It may be on the server of the staff.
        let channel = ticket_channel::read(chosen.unwrap_or(own_channel)).await;
        let Some(channel) = channel.filter(Found::takes_messages) else {
            return false;
        };

        let target = match self.holder {
            Some(id) => format!("<@{id}>"),
            None => mentions(&self.roles.ping).unwrap_or_default(),
        };
        let since = format!("<t:{}:f>", self.since.and_utc().timestamp());
        let mut text = self.said("tkt_staff_reminder", &target, &since);
        if channel.id != own_channel {
            text.push_str(&format!(" <#{own_channel}>"));
        }
        // Only the staff is notified: the member wrote last.
        let mentions = match self.holder {
            Some(id) => Mentions::of_member(id),
            None => Mentions::Only {
                users: Vec::new(),
                roles: self.roles.ping.clone(),
            },
        };
        let message = Message::text(text).notifying(mentions);
        match messages::post(&channel.id, &message).await {
            Ok(_) => true,
            Err(error) => {
                let ticket_id = self.ticket.id.as_str();
                tracing::warn!(%error, ticket_id, channel_id = channel.id, "rappel au staff impossible");
                false
            }
        }
    }

    /// Each reads it where they chose to: the dashboard, a private message, the summary.
    async fn notify(&self, db: &ADb) -> bool {
        let told = match self.holder {
            Some(id) => vec![id.to_string()],
            None => self.members_of_staff().await,
        };
        if told.is_empty() {
            return false;
        }
        let title = said(self.lang, "tkt_staff_reminder_title");
        let since = format!("<t:{}:R>", self.since.and_utc().timestamp());
        let message = self.said("tkt_staff_reminder_dash", "", &since);
        let link = format!("/tickets?ticket={}", self.ticket.id);
        let group_key = format!("ticket-staff-reminder:{}", self.ticket.id);
        let notice = Notice {
            guild_id: self.guild_id,
            user_id: "",
            kind: &TICKET_STAFF_REMINDER,
            title: &title,
            message: &message,
            severity: Severity::Warning,
            link: Some(&link),
            actor_id: None,
            data: None,
        };
        send_to_each(db, told.iter().map(String::as_str), &notice, || Ways {
            group_key: Some(&group_key),
            ..Ways::default()
        })
        .await;
        true
    }

    /// The members of the roles that handle the ticket, a role after the other.
    async fn members_of_staff(&self) -> Vec<String> {
        let members = match server::all_members(self.guild_id).await {
            Ok(members) => members,
            Err(error) => {
                tracing::warn!(%error, guild_id = self.guild_id, "staff des tickets illisible");
                return Vec::new();
            }
        };
        let mut found: Vec<String> = Vec::new();
        for role in &self.roles.staff {
            let held = members
                .iter()
                .filter(|member| !member.user.bot && member.has_role(role));
            for member in held {
                if found.len() == MOST_NOTIFIED {
                    return found;
                }
                if !found.iter().any(|id| id == member.id()) {
                    found.push(member.id().to_string());
                }
            }
        }
        found
    }

    fn said(&self, name: &str, target: &str, since: &str) -> String {
        let member = format!("<@{}>", self.ticket.user_id);
        let values = [("target", target), ("member", &member), ("since", since)];
        said_with(self.lang, name, &values).trim().to_string()
    }
}

/// The count is for the statistics.
async fn note_reminder(db: &ADb, ticket: &Model) -> Result<(), DbErr> {
    let reminded = ActiveModel {
        staff_reminder_sent_at: Set(Some(now())),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    let one_more = Expr::col(Column::StaffReminderCount).add(1);
    Entity::update_many()
        .set(reminded)
        .col_expr(Column::StaffReminderCount, one_more)
        .filter(Column::Id.eq(ticket.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}
