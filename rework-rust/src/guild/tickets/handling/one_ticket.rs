//! One ticket of the server: found for a route, and written as the dashboard
//! reads it.
use runique::prelude::Serialize;
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
    utils::aliases::ADb,
};

pub(crate) use crate::cycle::Actor;
use crate::cycle::NotDone;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_support::ticket::{Entity, Model};

#[derive(Deserialize)]
pub struct TicketInPath {
    pub(crate) ticket_id: String,
}

/// The ticket `ticket_id` among those of `data_id`, refused when it isn't one.
// Bot: tickets.ts, `prisma.ticket.findFirst({ where: { id, guildId } })`.
pub(crate) async fn find_ticket(
    db: &ADb,
    data_id: &str,
    ticket_id: String,
) -> Result<Model, Failure> {
    let ticket = search!(Entity => Id eq ticket_id, GuildId eq data_id)
        .first(db)
        .await?;
    ticket.ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.ticket_not_found")))
}

/// Why a step of a ticket didn't go through: the rule in the way, or the text under
/// `key`, the cause going to the logs.
pub(crate) fn not_done(why: NotDone, key: &str) -> Failure {
    match why {
        NotDone::Refused(why) => Failure::refused(StatusCode::BAD_REQUEST, &why),
        NotDone::Failed(why) => {
            tracing::error!(%why, key, "étape de ticket impossible");
            Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &t(key))
        }
    }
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
    origin_guild_id: Option<&'a str>,
    closed_spans: &'a Value,
    inactivity_alert_at: Option<IsoDate>,
    ai_auto_reply_at: Option<IsoDate>,
    github_issue_number: Option<i32>,
    github_issue_url: Option<&'a str>,
    sla_warned_at: Option<IsoDate>,
    sla_breached_at: Option<IsoDate>,
    approved_by: &'a [String],
    paused: bool,
    paused_until: Option<IsoDate>,
    paused_by_id: Option<&'a str>,
    close_requested_at: Option<IsoDate>,
    close_requested_by_id: Option<&'a str>,
    close_request_reason: Option<&'a str>,
    close_request_auto_hours: Option<i32>,
    close_request_message_id: Option<&'a str>,
    staff_note: Option<&'a str>,
    staff_note_by_id: Option<&'a str>,
    staff_note_at: Option<IsoDate>,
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
            origin_guild_id: ticket.origin_guild_id.as_deref(),
            closed_spans: &ticket.closed_spans,
            inactivity_alert_at: ticket.inactivity_alert_at.map(IsoDate),
            ai_auto_reply_at: ticket.ai_auto_reply_at.map(IsoDate),
            github_issue_number: ticket.github_issue_number,
            github_issue_url: ticket.github_issue_url.as_deref(),
            sla_warned_at: ticket.sla_warned_at.map(IsoDate),
            sla_breached_at: ticket.sla_breached_at.map(IsoDate),
            approved_by: ticket.approved_by.as_deref().unwrap_or_default(),
            paused: ticket.paused,
            paused_until: ticket.paused_until.map(IsoDate),
            paused_by_id: ticket.paused_by_id.as_deref(),
            close_requested_at: ticket.close_requested_at.map(IsoDate),
            close_requested_by_id: ticket.close_requested_by_id.as_deref(),
            close_request_reason: ticket.close_request_reason.as_deref(),
            close_request_auto_hours: ticket.close_request_auto_hours,
            close_request_message_id: ticket.close_request_message_id.as_deref(),
            staff_note: ticket.staff_note.as_deref(),
            staff_note_by_id: ticket.staff_note_by_id.as_deref(),
            staff_note_at: ticket.staff_note_at.map(IsoDate),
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

/// What a step answers: the ticket alone.
pub(crate) fn ticket_alone(ticket: &Model) -> Response {
    Json(ShownTicket::from(ticket)).into_response()
}
