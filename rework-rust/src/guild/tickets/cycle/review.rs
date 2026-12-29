//! The requests a member of the staff accepts before a ticket opens: asked, accepted by
//! as many people as the server wants, or refused.
// Bot: ticketService.ts, `createPendingTicketRequest`, `approvePendingTicket` and
// `rejectPendingTicket`.
use runique::sea_orm::{QuerySelect, TransactionTrait};
use runique::{prelude::*, translation::Lang};

use super::{
    Actor, NotDone, opening::Order, review_card as card, said, said_with, settings_of,
    ticket_channel,
};
use crate::{cycle::panel_types::PanelType, records::journal};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::{
    requests::messages,
    server_content::server::{self, ask_user},
};
use entities_support::ticket::{ActiveModel, Column, Entity, Model, TicketStatus};
use member_notifications::{
    kinds::TICKET_UPDATE,
    sending::{Notice, Severity, Ways, send_or_log},
};

/// The most approvals a server may ask for.
const MOST_APPROVALS: i32 = 3;

/// What became of an approval.
pub(crate) struct Approved {
    /// What the staff is told.
    pub told: String,
    /// The ticket, opened now; `None` while others have to accept too.
    pub ticket: Option<Model>,
}

/// Writes the request down and asks the staff, in the channel of the reviews.
pub(super) async fn ask(engine: &AEngine, order: &Order<'_>) -> Result<Model, NotDone> {
    let settings = order.settings;
    let chosen = [
        &settings.ticket_approval_channel_id,
        &settings.ticket_log_channel_id,
    ];
    let chosen = chosen.into_iter().flatten().find(|id| !id.is_empty());
    let channel = match chosen {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let channel = channel
        .filter(|channel| channel.is_text() && channel.guild_id.as_deref() == Some(order.guild_id));
    let missing = || NotDone::Refused(said(order.lang, "y3_ticket_no_review_channel"));
    let channel = channel.ok_or_else(missing)?;

    let mut row = order.row(TicketStatus::Pending);
    row.review_channel_id = Set(Some(channel.id.clone()));
    let ticket = order.save(engine, row).await?;
    let required = approvals(settings.ticket_approvals_required);
    let request = card::pending(&ticket, settings, required, order.lang);
    let message_id = messages::post(&channel.id, &request).await?;
    let mut asked: ActiveModel = ticket.into();
    asked.review_message_id = Set(Some(message_id));
    let ticket = asked.update(&engine.db).await?;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    Ok(ticket)
}

// Bot: ticketHelpdesk.ts, `normalizeApprovalsRequired`.
fn approvals(asked: i32) -> usize {
    asked.clamp(1, MOST_APPROVALS) as usize
}

/// Accepts the request of `ticket` on the server `guild_id`; the last approval needed
/// opens the ticket.
pub(crate) async fn approve(
    engine: &AEngine,
    guild_id: &str,
    ticket: Model,
    reviewer: &Actor<'_>,
) -> Result<Approved, NotDone> {
    let db = &engine.db;
    let lang = journal::spoken(engine, guild_id).await;
    let handled = || NotDone::Refused(said(&lang, "y3_ticket_already_handled"));
    if ticket.status != TicketStatus::Pending {
        return Err(handled());
    }
    let settings = settings_of(engine, guild_id, &lang, "y3_ticket_no_config").await?;
    let required = approvals(settings.ticket_approvals_required);
    let ticket = if required > 1 {
        let ticket = approved_by(engine, &ticket, reviewer, &lang).await?;
        let count = ticket.approved_by.as_ref().map_or(0, Vec::len);
        if count < required {
            card::show_progress(&ticket, &settings, required, &lang).await;
            tell_pages(&ticket.guild_id, live_updates::TICKETS);
            let (count, required) = (count.to_string(), required.to_string());
            let values = [("count", count.as_str()), ("required", &required)];
            return Ok(Approved {
                told: said_with(&lang, "tka_review_recorded", &values),
                ticket: None,
            });
        }
        ticket
    } else {
        ticket
    };

    // The button of Discord and the dashboard may act at once: one of them goes on.
    let reserved = ActiveModel {
        reviewed_by_id: Set(Some(reviewer.id.to_string())),
        reviewed_by_name: Set(Some(reviewer.username.to_string())),
        reviewed_at: Set(Some(now())),
        ..<ActiveModel as Default>::default()
    };
    if !change_pending(engine, &ticket.id, reserved).await? {
        return Err(handled());
    }
    let opened = open(engine, guild_id, &ticket, &lang).await;
    let workspace = match opened {
        Ok(workspace) => workspace,
        Err(why) => {
            release(engine, &ticket.id).await;
            return Err(why);
        }
    };

    card::decide(&ticket, card::Decision::Accepted, reviewer, &lang).await;
    let name = server_name(guild_id).await;
    let about = [("guild", name.as_str()), ("id", reviewer.id)];
    let body = said_with(&lang, "y3_ticket_notify_accepted_body", &about);
    let notice = Notice {
        guild_id,
        user_id: &ticket.user_id,
        kind: &TICKET_UPDATE,
        title: &said(&lang, "y3_ticket_notify_accepted_title"),
        message: &format!("{body}\n\n{}", workspace.told),
        severity: Severity::Success,
        link: None,
        actor_id: None,
        data: None,
    };
    send_or_log(db, notice, Ways::default()).await;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    Ok(Approved {
        told: workspace.told,
        ticket: Some(workspace.ticket),
    })
}

/// Adds the approval of `reviewer` to the request; two people at once count for two.
async fn approved_by(
    engine: &AEngine,
    ticket: &Model,
    reviewer: &Actor<'_>,
    lang: &Lang,
) -> Result<Model, NotDone> {
    let transaction = engine.db.begin().await?;
    let known = Entity::find_by_id(ticket.id.as_str())
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(known) = known.filter(|ticket| ticket.status == TicketStatus::Pending) else {
        return Err(NotDone::Refused(said(lang, "y3_ticket_already_handled")));
    };
    let mut approved_by = known.approved_by.clone().unwrap_or_default();
    if approved_by.iter().any(|id| id == reviewer.id) {
        let why = said(lang, "tka_review_already_approved");
        return Err(NotDone::Refused(why));
    }
    approved_by.push(reviewer.id.to_string());
    let mut counted: ActiveModel = known.into();
    counted.approved_by = Set(Some(approved_by));
    let ticket = counted.update(&transaction).await?;
    transaction.commit().await?;
    Ok(ticket)
}

/// Opens the ticket accepted.
async fn open(
    engine: &AEngine,
    guild_id: &str,
    ticket: &Model,
    lang: &Lang,
) -> Result<super::opening::Workspace, NotDone> {
    let settings = settings_of(engine, guild_id, lang, "y3_ticket_no_config").await?;
    let kind = PanelType::chosen(&settings, ticket.ticket_type_id.as_deref(), lang);
    let missing = || NotDone::Failed("serveur sans type de ticket".to_string());
    // Their name of today, the one of the request when Discord doesn't say.
    let account = ask_user(&ticket.user_id).await.ok().flatten();
    let username = account.map_or_else(|| ticket.username.clone(), |account| account.username);
    let order = Order {
        guild_id,
        data_id: &ticket.guild_id,
        user: Actor {
            id: &ticket.user_id,
            username: &username,
        },
        kind: &kind.ok_or_else(missing)?,
        settings: &settings,
        lang,
        reason: &ticket.reason,
        description: &ticket.description,
        existing: Some(ticket),
        waits_for_room: true,
    };
    order.fulfil(engine).await
}

/// Changes a request nobody has dealt with yet; whether it was one.
async fn change_pending(
    engine: &AEngine,
    ticket_id: &str,
    mut change: ActiveModel,
) -> Result<bool, DbErr> {
    change.updated_at = Set(now());
    let changed = Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(ticket_id))
        .filter(Column::Status.eq(TicketStatus::Pending))
        .filter(Column::ReviewedAt.is_null())
        .exec(&engine.db)
        .await?;
    Ok(changed.rows_affected == 1)
}

/// The ticket couldn't open: someone else may deal with the request.
async fn release(engine: &AEngine, ticket_id: &str) {
    let free = ActiveModel {
        reviewed_by_id: Set(None),
        reviewed_by_name: Set(None),
        reviewed_at: Set(None),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    let released = Entity::update_many()
        .set(free)
        .filter(Column::Id.eq(ticket_id))
        .filter(Column::Status.eq(TicketStatus::Pending))
        .exec(&engine.db)
        .await;
    if let Err(error) = released {
        tracing::error!(%error, ticket_id, "demande de ticket non rendue au staff");
    }
}

/// Refuses the request, and tells who asked, with the reason when there is one.
pub(crate) async fn reject(
    engine: &AEngine,
    guild_id: &str,
    ticket: Model,
    reviewer: &Actor<'_>,
    reason: Option<&str>,
) -> Result<(), NotDone> {
    let lang = journal::spoken(engine, guild_id).await;
    let refused = ActiveModel {
        status: Set(TicketStatus::Rejected),
        rejection_reason: Set(reason.map(str::to_string)),
        reviewed_by_id: Set(Some(reviewer.id.to_string())),
        reviewed_by_name: Set(Some(reviewer.username.to_string())),
        reviewed_at: Set(Some(now())),
        ..<ActiveModel as Default>::default()
    };
    if !change_pending(engine, &ticket.id, refused).await? {
        let why = said(&lang, "y3_ticket_already_handled");
        return Err(NotDone::Refused(why));
    }

    card::decide(&ticket, card::Decision::Refused(reason), reviewer, &lang).await;
    let name = server_name(guild_id).await;
    let mut body = said_with(&lang, "y3_ticket_notify_rejected_body", &[("guild", &name)]);
    if let Some(reason) = reason {
        let reason = [("reason", reason)];
        body.push_str("\n\n");
        body.push_str(&said_with(&lang, "y3_ticket_reason_motive", &reason));
    }
    let notice = Notice {
        guild_id,
        user_id: &ticket.user_id,
        kind: &TICKET_UPDATE,
        title: &said(&lang, "y3_ticket_notify_rejected_title"),
        message: &body,
        severity: Severity::Error,
        link: None,
        actor_id: None,
        data: None,
    };
    send_or_log(&engine.db, notice, Ways::default()).await;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    Ok(())
}

async fn server_name(guild_id: &str) -> String {
    let known = server::server(guild_id).await.ok();
    let known = known.as_deref().and_then(Option::as_ref);
    known.map_or_else(|| guild_id.to_string(), |server| server.name.clone())
}
