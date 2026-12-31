//! What each setting of the tickets accepts, by its column: the same for the form of the
//! page and for the route `PATCH /tickets/config`.
use std::ops::RangeInclusive;

use super::{ticket_settings::TicketSettings, web_address::is_address};
use base_writing::{format::is_discord_id, sent_values::cut_text};
use form_shared::once_each;

const USUAL_COLOUR: &str = "#5865F2";
const MINUTES_IN_A_WEEK: i32 = 7 * 24 * 60;
const HOURS_IN_A_MONTH: i32 = 30 * 24;
const MOST_ROLES: usize = 25;
const LONGEST_SECRET: usize = 120;

/// The lists of values: the first is the usual one, for anything else.
static CHOICES: [(&str, &[&str]); 6] = [
    ("ticket_embed_type", &["BUTTONS", "DROPDOWN"]),
    ("ticket_mode", &["CHANNEL", "DM", "THREAD"]),
    (
        "ticket_staff_reminder_target",
        &["TICKET", "DASHBOARD", "CHANNEL"],
    ),
    ("ticket_quota_staff_load_mode", &["OFF", "WARN", "BLOCK"]),
    ("ticket_out_of_hours_mode", &["NOTICE", "BLOCK"]),
    ("ticket_transcript_end", &["DELETION", "CLOSE"]),
];

/// The numbers, with their usual value and their limits. A quota is at least 1:
/// one of 0 would close the feature without a word, which its switch is for.
pub(super) static NUMBERS: [(&str, i32, RangeInclusive<i32>); 12] = [
    ("ticket_inactivity_hours", 24, i32::MIN..=i32::MAX),
    ("ticket_staff_reminder_minutes", 60, 1..=MINUTES_IN_A_WEEK),
    ("ticket_satisfaction_comment_timeout", 120, 30..=900),
    ("ticket_recording_notice_seconds", 10, 5..=30),
    ("ticket_quota_open_max", 1, 1..=50),
    ("ticket_quota_cooldown_minutes", 30, 1..=MINUTES_IN_A_WEEK),
    ("ticket_quota_period_max", 5, 1..=500),
    ("ticket_quota_period_hours", 24, 1..=HOURS_IN_A_MONTH),
    ("ticket_quota_staff_load_max", 5, 1..=200),
    ("ticket_quota_reopen_max", 3, 1..=50),
    ("ticket_inactivity_close_hours", 24, 1..=168),
    ("ticket_approvals_required", 1, 1..=3),
];

/// How soon a ticket is to be answered: the longest, none for 0 and below.
pub(super) static OBJECTIVES: [(&str, i32); 2] = [
    ("ticket_sla_first_response_minutes", MINUTES_IN_A_WEEK),
    ("ticket_sla_resolution_hours", HOURS_IN_A_MONTH),
];

/// What is longer is cut.
static LONGEST: [(&str, usize); 4] = [
    ("ticket_satisfaction_comment_question", 200),
    ("ticket_inbound_email_address", 160),
    ("ticket_recording_notice_text", 3000),
    ("ticket_out_of_hours_message", 1000),
];

pub(super) const BOXES: [&str; 30] = [
    "ticket_allow_overclaim",
    "ticket_auto_claim_on_reply",
    "ticket_inactivity_enabled",
    "ticket_staff_reminder_enabled",
    "ticket_satisfaction_comment_enabled",
    "ticket_satisfaction_log_anonymous",
    "ticket_lock_until_claim",
    "ticket_approval_enabled",
    "ticket_archive_keep_opener_view",
    "ticket_history_panel_enabled",
    "ticket_self_reopen_enabled",
    "ticket_self_delete_enabled",
    "ticket_web_form_enabled",
    "ticket_inbound_email_enabled",
    "ticket_recording_notice_enabled",
    "ticket_quota_open_enabled",
    "ticket_quota_cooldown_enabled",
    "ticket_quota_period_enabled",
    "ticket_quota_reopen_enabled",
    "ticket_auto_assign_enabled",
    "ticket_inactivity_close_enabled",
    "ticket_ai_enabled",
    "ticket_ai_auto_reply_enabled",
    "ticket_kb_suggest_enabled",
    "ticket_transcript_skip_closed",
    "ticket_transcript_dm_opener",
    "ticket_transcript_dm_staff",
    "ticket_panel_show_types",
    "ticket_sla_alerts_enabled",
    "ticket_sla_escalate_priority",
];

/// The rules of each setting, by its column.
impl TicketSettings {
    pub const BAD_ADDRESS: &'static str = "api.ticket_address_invalid";

    /// The value `sent` if it is one of those of `column`, else the usual one.
    pub fn one_of(column: &str, sent: Option<&str>) -> String {
        let choices = CHOICES.iter().find(|(choice, _)| *choice == column);
        let known = choices.map_or(&[][..], |(_, known)| *known);
        let chosen = known.iter().find(|known| Some(**known) == sent);
        let chosen = chosen.or(known.first()).copied();
        chosen.unwrap_or_default().to_string()
    }

    /// The number `sent` within the limits of `column`, the usual one without any.
    pub fn within(column: &str, sent: Option<f64>) -> i32 {
        let number = NUMBERS.iter().find(|(number, ..)| *number == column);
        let (_, usual, limits) = number.unwrap_or(&NUMBERS[0]);
        sent.map_or(*usual, |sent| {
            (sent as i32).clamp(*limits.start(), *limits.end())
        })
    }

    /// The objective `sent`, `None` for none.
    pub fn objective(column: &str, sent: Option<f64>) -> Option<i32> {
        let objective = OBJECTIVES
            .iter()
            .find(|(objective, _)| *objective == column);
        let longest = objective.map_or(i32::MAX, |(_, longest)| *longest);
        let sent = sent.map(|sent| sent as i32).filter(|sent| *sent > 0);
        sent.map(|sent| Ord::min(sent, longest))
    }

    /// The text `sent`, cut to what `column` holds.
    pub fn cut_for<'a>(column: &str, sent: &'a str) -> &'a str {
        let longest = LONGEST.iter().find(|(text, _)| *text == column);
        longest.map_or(sent, |(_, longest)| cut_text(sent, *longest))
    }

    pub fn colour(sent: Option<String>) -> String {
        sent.unwrap_or_else(|| USUAL_COLOUR.to_string())
    }

    /// The roles among those `sent`, each once.
    pub fn roles_among<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
        let roles = sent.filter(|id| is_discord_id(id));
        let mut roles = once_each(roles.map(str::to_string));
        roles.truncate(MOST_ROLES);
        roles
    }

    /// The channel `sent`, which may be on another server, the staff's.
    pub fn reminder_channel(sent: &str) -> Option<String> {
        let is_id = (15..=25).contains(&sent.len()) && sent.bytes().all(|b| b.is_ascii_digit());
        is_id.then(|| sent.to_string())
    }

    /// The address `sent`, `None` for none, or why it can't be one.
    pub fn address_in(sent: &str) -> Result<Option<String>, &'static str> {
        let address = sent.trim().to_lowercase();
        if address.is_empty() {
            Ok(None)
        } else if is_address(&address) {
            Ok(Some(address))
        } else {
            Err(Self::BAD_ADDRESS)
        }
    }

    /// What is kept of the secret `sent`.
    pub fn secret_in(sent: &str) -> &str {
        cut_text(sent.trim(), LONGEST_SECRET)
    }
}
