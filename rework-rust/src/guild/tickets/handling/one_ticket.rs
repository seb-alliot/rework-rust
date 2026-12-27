//! One ticket of the server: found for a route, and written as the dashboard
//! reads it.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_web::response::Failure;
use base_writing::format::IsoDate;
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

/// The whole line, named as in the bot's own answer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShownTicket<'a> {
    id: &'a str,
    guild_id: &'a str,
    channel_id: Option<&'a str>,
    mode: &'a str,
    thread_id: Option<&'a str>,
    ticket_type_id: Option<&'a str>,
    ticket_type_label: Option<&'a str>,
    staff_role_id: Option<&'a str>,
    category_id: Option<&'a str>,
    user_id: &'a str,
    username: &'a str,
    reason: &'a str,
    description: &'a str,
    status: &'static str,
    claimed_by_id: Option<&'a str>,
    claimed_by_name: Option<&'a str>,
    closed_by_id: Option<&'a str>,
    closed_by_name: Option<&'a str>,
    transcript_id: Option<&'a str>,
    restore_count: i32,
    last_restored_at: Option<IsoDate>,
    created_at: IsoDate,
    updated_at: IsoDate,
    closed_at: Option<IsoDate>,
    first_response_at: Option<IsoDate>,
    first_responder_id: Option<&'a str>,
    last_member_message_at: Option<IsoDate>,
    last_staff_message_at: Option<IsoDate>,
    priority: &'a str,
    tags: &'a [String],
    inactivity_alert_sent: bool,
    staff_reminder_sent_at: Option<IsoDate>,
    staff_reminder_count: i32,
    is_anonymous: bool,
    staff_server_guild_id: Option<&'a str>,
    lock_until_claim: bool,
    review_channel_id: Option<&'a str>,
    review_message_id: Option<&'a str>,
    reviewed_by_id: Option<&'a str>,
    reviewed_by_name: Option<&'a str>,
    reviewed_at: Option<IsoDate>,
    rejection_reason: Option<&'a str>,
    queued_at: Option<IsoDate>,
    queue_scope: Option<&'a str>,
    archived_by_id: Option<&'a str>,
    archived_by_name: Option<&'a str>,
    archived_at: Option<IsoDate>,
    archived_from_category_id: Option<&'a str>,
    deletion_locked: bool,
    deletion_locked_until: Option<IsoDate>,
    deletion_locked_by_id: Option<&'a str>,
    deletion_locked_by_name: Option<&'a str>,
    deletion_lock_reason: Option<&'a str>,
    mood_label: Option<&'a str>,
    mood_score: Option<f64>,
    peak_toxicity: Option<f64>,
    mood_updated_at: Option<IsoDate>,
    source: &'a str,
    requester_email: Option<&'a str>,
    web_access_token: Option<&'a str>,
}

impl<'a> From<&'a Model> for ShownTicket<'a> {
    fn from(ticket: &'a Model) -> Self {
        Self {
            id: &ticket.id,
            guild_id: &ticket.guild_id,
            channel_id: ticket.channel_id.as_deref(),
            mode: &ticket.mode,
            thread_id: ticket.thread_id.as_deref(),
            ticket_type_id: ticket.ticket_type_id.as_deref(),
            ticket_type_label: ticket.ticket_type_label.as_deref(),
            staff_role_id: ticket.staff_role_id.as_deref(),
            category_id: ticket.category_id.as_deref(),
            user_id: &ticket.user_id,
            username: &ticket.username,
            reason: &ticket.reason,
            description: &ticket.description,
            status: ticket.status.db_value(),
            claimed_by_id: ticket.claimed_by_id.as_deref(),
            claimed_by_name: ticket.claimed_by_name.as_deref(),
            closed_by_id: ticket.closed_by_id.as_deref(),
            closed_by_name: ticket.closed_by_name.as_deref(),
            transcript_id: ticket.transcript_id.as_deref(),
            restore_count: ticket.restore_count,
            last_restored_at: ticket.last_restored_at.map(IsoDate),
            created_at: IsoDate(ticket.created_at),
            updated_at: IsoDate(ticket.updated_at),
            closed_at: ticket.closed_at.map(IsoDate),
            first_response_at: ticket.first_response_at.map(IsoDate),
            first_responder_id: ticket.first_responder_id.as_deref(),
            last_member_message_at: ticket.last_member_message_at.map(IsoDate),
            last_staff_message_at: ticket.last_staff_message_at.map(IsoDate),
            priority: &ticket.priority,
            tags: ticket.tags.as_deref().unwrap_or_default(),
            inactivity_alert_sent: ticket.inactivity_alert_sent,
            staff_reminder_sent_at: ticket.staff_reminder_sent_at.map(IsoDate),
            staff_reminder_count: ticket.staff_reminder_count,
            is_anonymous: ticket.is_anonymous,
            staff_server_guild_id: ticket.staff_server_guild_id.as_deref(),
            lock_until_claim: ticket.lock_until_claim,
            review_channel_id: ticket.review_channel_id.as_deref(),
            review_message_id: ticket.review_message_id.as_deref(),
            reviewed_by_id: ticket.reviewed_by_id.as_deref(),
            reviewed_by_name: ticket.reviewed_by_name.as_deref(),
            reviewed_at: ticket.reviewed_at.map(IsoDate),
            rejection_reason: ticket.rejection_reason.as_deref(),
            queued_at: ticket.queued_at.map(IsoDate),
            queue_scope: ticket.queue_scope.as_deref(),
            archived_by_id: ticket.archived_by_id.as_deref(),
            archived_by_name: ticket.archived_by_name.as_deref(),
            archived_at: ticket.archived_at.map(IsoDate),
            archived_from_category_id: ticket.archived_from_category_id.as_deref(),
            deletion_locked: ticket.deletion_locked,
            deletion_locked_until: ticket.deletion_locked_until.map(IsoDate),
            deletion_locked_by_id: ticket.deletion_locked_by_id.as_deref(),
            deletion_locked_by_name: ticket.deletion_locked_by_name.as_deref(),
            deletion_lock_reason: ticket.deletion_lock_reason.as_deref(),
            mood_label: ticket.mood_label.as_deref(),
            mood_score: ticket.mood_score,
            peak_toxicity: ticket.peak_toxicity,
            mood_updated_at: ticket.mood_updated_at.map(IsoDate),
            source: &ticket.source,
            requester_email: ticket.requester_email.as_deref(),
            web_access_token: ticket.web_access_token.as_deref(),
        }
    }
}

#[derive(Serialize)]
struct TicketAnswer<'a> {
    success: bool,
    ticket: ShownTicket<'a>,
}

/// What a route that changed `ticket` answers.
pub(crate) fn changed_ticket(ticket: &Model) -> Response {
    Json(TicketAnswer {
        success: true,
        ticket: ticket.into(),
    })
    .into_response()
}
