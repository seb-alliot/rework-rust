//! One ticket of the server: found for a route, and written as the dashboard
//! reads it.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base::common::{web::response::Failure, writing::format::iso_date};
use entities_support::ticket::{Column, Entity, Model};

#[derive(Deserialize)]
pub struct TicketInPath {
    pub(crate) ticket_id: String,
}

/// Who acts on a ticket from the dashboard.
pub(crate) struct Actor<'a> {
    pub id: &'a str,
    pub username: &'a str,
}

impl<'a> Actor<'a> {
    /// The member signed in; `unnamed` stands for a name the session lost.
    pub fn signed_in(id: &'a str, username: &'a str, unnamed: &'a str) -> Self {
        let username = if username.is_empty() {
            unnamed
        } else {
            username
        };
        Self { id, username }
    }
}

/// The ticket `ticket_id` among those of `data_id`, refused when it isn't one.
// Bot: tickets.ts, `prisma.ticket.findFirst({ where: { id, guildId } })`.
pub(crate) async fn find_ticket(
    db: &ADb,
    data_id: &str,
    ticket_id: String,
) -> Result<Model, Failure> {
    let ticket = Entity::find()
        .filter(Column::Id.eq(ticket_id))
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    ticket.ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.ticket_not_found")))
}

/// The whole line, named and ordered as the bot's own answer.
pub(crate) fn ticket_as_json(ticket: &Model) -> Value {
    let date = |date: &Option<NaiveDateTime>| date.as_ref().map(iso_date);
    // Two halves: one `json!` of sixty keys goes past the macro recursion limit.
    let mut shown = json!({
        "id": ticket.id,
        "guildId": ticket.guild_id,
        "channelId": ticket.channel_id,
        "mode": ticket.mode,
        "threadId": ticket.thread_id,
        "ticketTypeId": ticket.ticket_type_id,
        "ticketTypeLabel": ticket.ticket_type_label,
        "staffRoleId": ticket.staff_role_id,
        "categoryId": ticket.category_id,
        "userId": ticket.user_id,
        "username": ticket.username,
        "reason": ticket.reason,
        "description": ticket.description,
        "status": ticket.status.db_value(),
        "claimedById": ticket.claimed_by_id,
        "claimedByName": ticket.claimed_by_name,
        "closedById": ticket.closed_by_id,
        "closedByName": ticket.closed_by_name,
        "transcriptId": ticket.transcript_id,
        "restoreCount": ticket.restore_count,
        "lastRestoredAt": date(&ticket.last_restored_at),
        "createdAt": iso_date(&ticket.created_at),
        "updatedAt": iso_date(&ticket.updated_at),
        "closedAt": date(&ticket.closed_at),
        "firstResponseAt": date(&ticket.first_response_at),
        "firstResponderId": ticket.first_responder_id,
        "lastMemberMessageAt": date(&ticket.last_member_message_at),
        "lastStaffMessageAt": date(&ticket.last_staff_message_at),
        "priority": ticket.priority,
        "tags": ticket.tags.clone().unwrap_or_default(),
    });
    let later = json!({
        "inactivityAlertSent": ticket.inactivity_alert_sent,
        "staffReminderSentAt": date(&ticket.staff_reminder_sent_at),
        "staffReminderCount": ticket.staff_reminder_count,
        "isAnonymous": ticket.is_anonymous,
        "staffServerGuildId": ticket.staff_server_guild_id,
        "lockUntilClaim": ticket.lock_until_claim,
        "reviewChannelId": ticket.review_channel_id,
        "reviewMessageId": ticket.review_message_id,
        "reviewedById": ticket.reviewed_by_id,
        "reviewedByName": ticket.reviewed_by_name,
        "reviewedAt": date(&ticket.reviewed_at),
        "rejectionReason": ticket.rejection_reason,
        "queuedAt": date(&ticket.queued_at),
        "queueScope": ticket.queue_scope,
        "archivedById": ticket.archived_by_id,
        "archivedByName": ticket.archived_by_name,
        "archivedAt": date(&ticket.archived_at),
        "archivedFromCategoryId": ticket.archived_from_category_id,
        "deletionLocked": ticket.deletion_locked,
        "deletionLockedUntil": date(&ticket.deletion_locked_until),
        "deletionLockedById": ticket.deletion_locked_by_id,
        "deletionLockedByName": ticket.deletion_locked_by_name,
        "deletionLockReason": ticket.deletion_lock_reason,
        "moodLabel": ticket.mood_label,
        "moodScore": ticket.mood_score,
        "peakToxicity": ticket.peak_toxicity,
        "moodUpdatedAt": date(&ticket.mood_updated_at),
        "source": ticket.source,
        "requesterEmail": ticket.requester_email,
        "webAccessToken": ticket.web_access_token,
    });
    if let (Value::Object(shown), Value::Object(later)) = (&mut shown, later) {
        shown.extend(later);
    }
    shown
}
