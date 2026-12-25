//! `POST /dashboard/{guild_id}/tickets/config/save`: how the tickets of the server work.
//! The page sends every setting at once, shown or not.
//! `guild::tickets::change_settings` saves them, and holds its own route to the same
//! rules; it also keeps the secret of the mail relay, and looks for another server with
//! the same address.
use std::ops::RangeInclusive;

use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{
    ticket_lists::{KINDS, MOST_PROFILES, PROFILES, TicketKind, TicketProfile, places_in},
    web_address::is_address,
};
use base::common::{web::sent_values::cut_text, writing::format::is_discord_id};
use entities_servers::guild::{self, ActiveModel};
use form_shared::{
    leave_labels_to_page, name_field_as, once_each, refuse,
    sent_columns::{as_list, as_typed, listed, make_whole, words_or_none},
    sent_in_camel_case,
    settings_parts::{field_text, several_ids, toggle},
};

const USUAL_COLOUR: &str = "#5865F2";
const MINUTES_IN_A_WEEK: i32 = 7 * 24 * 60;
const HOURS_IN_A_MONTH: i32 = 30 * 24;
const MOST_ROLES: usize = 25;
const LONGEST_SECRET: usize = 120;

/// The address of the form members open a ticket with, outside Discord.
const ADDRESS: &str = "ticket_web_slug";
/// The secret of the mail relay: `guild::tickets::change_settings` writes its column.
const SECRET: &str = "mail_secret";

/// The lists of values: the first is the usual one, for anything else.
static CHOICES: [(&str, &[&str]); 4] = [
    ("ticket_embed_type", &["BUTTONS", "DROPDOWN"]),
    ("ticket_mode", &["CHANNEL", "DM", "THREAD"]),
    (
        "ticket_staff_reminder_target",
        &["TICKET", "DASHBOARD", "CHANNEL"],
    ),
    ("ticket_quota_staff_load_mode", &["OFF", "WARN", "BLOCK"]),
];

/// The numbers, with their usual value and their limits. A quota is at least 1:
/// one of 0 would close the feature without a word, which its switch is for.
static NUMBERS: [(&str, i32, RangeInclusive<i32>); 10] = [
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
];

/// How soon a ticket is to be answered: the longest, none for 0 and below.
static OBJECTIVES: [(&str, i32); 2] = [
    ("ticket_sla_first_response_minutes", MINUTES_IN_A_WEEK),
    ("ticket_sla_resolution_hours", HOURS_IN_A_MONTH),
];

/// What is longer is cut.
static LONGEST: [(&str, usize); 3] = [
    ("ticket_satisfaction_comment_question", 200),
    ("ticket_inbound_email_address", 160),
    ("ticket_recording_notice_text", 3000),
];

const BOXES: [&str; 19] = [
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
];

#[form(
    schema = guild,
    fields = [
        ticket_category_id, ticket_log_channel_id, ticket_staff_role_id, ticket_staff_role_ids,
        ticket_supervisor_role_ids, ticket_ping_role_ids, ticket_channel_id, ticket_embed_title,
        ticket_embed_desc, ticket_embed_button_text, ticket_embed_color, ticket_embed_type,
        ticket_embed_thumbnail, ticket_embed_image, ticket_embed_footer,
        ticket_embed_author_name, ticket_embed_author_icon, ticket_welcome_title,
        ticket_welcome_desc, ticket_welcome_color, ticket_welcome_thumbnail,
        ticket_welcome_image, ticket_welcome_footer, ticket_mode, ticket_dm_relay_channel_id,
        ticket_allow_overclaim, ticket_overclaim_permission, ticket_auto_claim_on_reply,
        ticket_inactivity_enabled, ticket_inactivity_hours, ticket_inactivity_message,
        ticket_staff_reminder_enabled, ticket_staff_reminder_minutes,
        ticket_staff_reminder_target, ticket_staff_reminder_channel_id,
        ticket_satisfaction_comment_enabled, ticket_satisfaction_comment_question,
        ticket_satisfaction_comment_timeout, ticket_satisfaction_log_channel_id,
        ticket_satisfaction_log_anonymous, ticket_lock_until_claim, ticket_approval_enabled,
        ticket_approval_channel_id, ticket_archive_category_id, ticket_archive_keep_opener_view,
        ticket_history_panel_enabled, ticket_self_reopen_enabled, ticket_self_delete_enabled,
        ticket_web_form_enabled, ticket_web_slug, ticket_inbound_email_enabled,
        ticket_inbound_email_address, ticket_recording_notice_enabled,
        ticket_recording_notice_seconds, ticket_recording_notice_text,
        ticket_quota_open_enabled, ticket_quota_open_max, ticket_quota_cooldown_enabled,
        ticket_quota_cooldown_minutes, ticket_quota_period_enabled, ticket_quota_period_max,
        ticket_quota_period_hours, ticket_quota_staff_load_mode, ticket_quota_staff_load_max,
        ticket_quota_staff_load_bypass_role_ids, ticket_quota_reopen_enabled,
        ticket_quota_reopen_max, ticket_sla_first_response_minutes, ticket_sla_resolution_hours
    ]
)]
pub struct TicketSettings;

/// The rules of each setting, by its column.
impl TicketSettings {
    pub const NAME: &'static str = "ticket_config";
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

impl TicketSettings {
    /// Brings its numbers back to whole ones. After `request.form`.
    pub fn with_whole_numbers(&mut self) {
        let numbers = NUMBERS.iter().map(|(name, ..)| *name);
        let objectives = OBJECTIVES.iter().map(|(name, _)| *name);
        let names: Vec<&str> = numbers.chain(objectives).collect();
        make_whole(self.forms_mut(), &names);
    }

    pub fn address(&self) -> Option<String> {
        words_or_none(self.forms(), ADDRESS)
    }

    pub fn secret(&self) -> &str {
        field_text(self.forms(), SECRET)
    }

    pub fn takes_mails(&self) -> bool {
        self.is_on("ticket_inbound_email_enabled")
    }

    /// The kinds of tickets, in the order of the page. `sent`: what the browser sent,
    /// whose token was checked.
    pub fn kinds(sent: &StrMap) -> Value {
        let places = places_in(sent, KINDS).into_iter();
        let kinds: Vec<Value> = places
            .map(|at| Value::Object(TicketKind::sent_at(sent, at)))
            .collect();
        json!(kinds)
    }

    /// The profiles of the staff, in the order of the page.
    pub fn profiles(sent: &StrMap) -> Value {
        let places = places_in(sent, PROFILES).into_iter();
        let profiles: Vec<Value> = places
            .filter(|at| *at < MOST_PROFILES)
            .map(|at| Value::Object(TicketProfile::sent_at(sent, at)))
            .collect();
        json!(profiles)
    }

    fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }

    fn text(&self, name: &str) -> String {
        field_text(self.forms(), name).to_string()
    }

    fn kept(&self, name: &str) -> Option<String> {
        words_or_none(self.forms(), name)
    }

    /// An emptied number counts as 0.
    fn number(&self, name: &str) -> i32 {
        let number = self.cleaned::<i32>(name).map_or(0.0, f64::from);
        Self::within(name, Some(number))
    }

    fn target(&self, name: &str) -> Option<i32> {
        Self::objective(name, self.cleaned::<i32>(name).map(f64::from))
    }

    fn choice(&self, name: &str) -> String {
        Self::one_of(name, Some(field_text(self.forms(), name)))
    }

    fn roles(&self, name: &str) -> Option<Vec<String>> {
        let ids = listed(self.forms(), name);
        Some(Self::roles_among(ids.iter().map(String::as_str)))
    }

    fn colour_of(&self, name: &str) -> String {
        Self::colour(self.kept(name))
    }

    fn cut_text(&self, name: &str) -> String {
        Self::cut_for(name, field_text(self.forms(), name)).to_string()
    }

    /// What the form writes, once it is valid, without the lists nor the secret. An
    /// emptied text is written empty: the bot then uses its own, in the language of the
    /// server.
    pub fn changes(&self) -> ActiveModel {
        self.with_limits(self.with_rules(self.looks()))
    }

    fn looks(&self) -> ActiveModel {
        ActiveModel {
            ticket_category_id: Set(self.kept("ticket_category_id")),
            ticket_log_channel_id: Set(self.kept("ticket_log_channel_id")),
            ticket_staff_role_id: Set(self.kept("ticket_staff_role_id")),
            ticket_staff_role_ids: Set(self.roles("ticket_staff_role_ids")),
            ticket_supervisor_role_ids: Set(self.roles("ticket_supervisor_role_ids")),
            ticket_ping_role_ids: Set(self.roles("ticket_ping_role_ids")),
            ticket_channel_id: Set(self.kept("ticket_channel_id")),
            ticket_embed_title: Set(self.text("ticket_embed_title")),
            ticket_embed_desc: Set(self.text("ticket_embed_desc")),
            ticket_embed_button_text: Set(self.text("ticket_embed_button_text")),
            ticket_embed_color: Set(self.colour_of("ticket_embed_color")),
            ticket_embed_type: Set(self.choice("ticket_embed_type")),
            ticket_embed_thumbnail: Set(self.kept("ticket_embed_thumbnail")),
            ticket_embed_image: Set(self.kept("ticket_embed_image")),
            ticket_embed_footer: Set(self.kept("ticket_embed_footer")),
            ticket_embed_author_name: Set(self.kept("ticket_embed_author_name")),
            ticket_embed_author_icon: Set(self.kept("ticket_embed_author_icon")),
            ticket_welcome_title: Set(self.text("ticket_welcome_title")),
            ticket_welcome_desc: Set(self.text("ticket_welcome_desc")),
            ticket_welcome_color: Set(self.colour_of("ticket_welcome_color")),
            ticket_welcome_thumbnail: Set(self.kept("ticket_welcome_thumbnail")),
            ticket_welcome_image: Set(self.kept("ticket_welcome_image")),
            ticket_welcome_footer: Set(self.text("ticket_welcome_footer")),
            ticket_mode: Set(self.choice("ticket_mode")),
            ticket_dm_relay_channel_id: Set(self.kept("ticket_dm_relay_channel_id")),
            // The page doesn't send them: each kind of ticket has its own questions.
            ticket_form_enabled: Set(true),
            ticket_form_custom_fields: Set(None),
            ..<ActiveModel as Default>::default()
        }
    }

    fn with_rules(&self, changes: ActiveModel) -> ActiveModel {
        let inbound = self.cut_text("ticket_inbound_email_address");
        let notice = self.cut_text("ticket_recording_notice_text");
        let reminds_in = field_text(self.forms(), "ticket_staff_reminder_channel_id");
        ActiveModel {
            ticket_allow_overclaim: Set(self.is_on("ticket_allow_overclaim")),
            ticket_overclaim_permission: Set(self.text("ticket_overclaim_permission")),
            ticket_auto_claim_on_reply: Set(self.is_on("ticket_auto_claim_on_reply")),
            ticket_inactivity_enabled: Set(self.is_on("ticket_inactivity_enabled")),
            ticket_inactivity_hours: Set(self.number("ticket_inactivity_hours")),
            ticket_inactivity_message: Set(self.text("ticket_inactivity_message")),
            ticket_staff_reminder_enabled: Set(self.is_on("ticket_staff_reminder_enabled")),
            ticket_staff_reminder_minutes: Set(self.number("ticket_staff_reminder_minutes")),
            ticket_staff_reminder_target: Set(self.choice("ticket_staff_reminder_target")),
            ticket_staff_reminder_channel_id: Set(Self::reminder_channel(reminds_in)),
            ticket_satisfaction_comment_enabled: Set(
                self.is_on("ticket_satisfaction_comment_enabled")
            ),
            ticket_satisfaction_comment_question: Set(
                self.cut_text("ticket_satisfaction_comment_question")
            ),
            ticket_satisfaction_comment_timeout: Set(
                self.number("ticket_satisfaction_comment_timeout")
            ),
            ticket_satisfaction_log_channel_id: Set(self.kept("ticket_satisfaction_log_channel_id")),
            ticket_satisfaction_log_anonymous: Set(self.is_on("ticket_satisfaction_log_anonymous")),
            ticket_lock_until_claim: Set(self.is_on("ticket_lock_until_claim")),
            ticket_approval_enabled: Set(self.is_on("ticket_approval_enabled")),
            ticket_approval_channel_id: Set(self.kept("ticket_approval_channel_id")),
            ticket_archive_category_id: Set(self.kept("ticket_archive_category_id")),
            ticket_archive_keep_opener_view: Set(self.is_on("ticket_archive_keep_opener_view")),
            ticket_history_panel_enabled: Set(self.is_on("ticket_history_panel_enabled")),
            ticket_self_reopen_enabled: Set(self.is_on("ticket_self_reopen_enabled")),
            ticket_self_delete_enabled: Set(self.is_on("ticket_self_delete_enabled")),
            ticket_web_form_enabled: Set(self.is_on("ticket_web_form_enabled")),
            ticket_web_slug: Set(self.address()),
            ticket_inbound_email_enabled: Set(self.takes_mails()),
            ticket_inbound_email_address: Set((!inbound.is_empty()).then_some(inbound)),
            ticket_recording_notice_enabled: Set(self.is_on("ticket_recording_notice_enabled")),
            ticket_recording_notice_seconds: Set(self.number("ticket_recording_notice_seconds")),
            ticket_recording_notice_text: Set((!notice.is_empty()).then_some(notice)),
            ..changes
        }
    }

    fn with_limits(&self, changes: ActiveModel) -> ActiveModel {
        // The roles a full staff doesn't stop are kept as sent.
        let bypassed = listed(self.forms(), "ticket_quota_staff_load_bypass_role_ids");
        ActiveModel {
            ticket_quota_open_enabled: Set(self.is_on("ticket_quota_open_enabled")),
            ticket_quota_open_max: Set(self.number("ticket_quota_open_max")),
            ticket_quota_cooldown_enabled: Set(self.is_on("ticket_quota_cooldown_enabled")),
            ticket_quota_cooldown_minutes: Set(self.number("ticket_quota_cooldown_minutes")),
            ticket_quota_period_enabled: Set(self.is_on("ticket_quota_period_enabled")),
            ticket_quota_period_max: Set(self.number("ticket_quota_period_max")),
            ticket_quota_period_hours: Set(self.number("ticket_quota_period_hours")),
            ticket_quota_staff_load_mode: Set(self.choice("ticket_quota_staff_load_mode")),
            ticket_quota_staff_load_max: Set(self.number("ticket_quota_staff_load_max")),
            ticket_quota_staff_load_bypass_role_ids: Set(Some(bypassed)),
            ticket_quota_reopen_enabled: Set(self.is_on("ticket_quota_reopen_enabled")),
            ticket_quota_reopen_max: Set(self.number("ticket_quota_reopen_max")),
            ticket_sla_first_response_minutes: Set(self.target("ticket_sla_first_response_minutes")),
            ticket_sla_resolution_hours: Set(self.target("ticket_sla_resolution_hours")),
            ..changes
        }
    }
}

/// Gives the field `name` the value it has until the browser sends another.
fn prefill(form: &mut Forms, name: &str, usual: &str) {
    if let Some(field) = form.field_mut(name) {
        field.set_value(usual);
    }
}

#[async_trait]
impl RuniqueForm for TicketSettings {
    fn customize(form: &mut Forms) {
        // Nothing is asked for: a setting left empty has a usual value.
        for name in <Self as ModelForm>::fields().unwrap_or_default() {
            let usual = NUMBERS.iter().find(|(number, ..)| number == name);
            if let Some((_, usual, _)) = usual {
                form.field_required(name, false);
                prefill(form, name, &usual.to_string());
            } else if OBJECTIVES.iter().any(|(objective, _)| objective == name) {
                form.field_required(name, false);
            } else if BOXES.contains(name) {
                toggle(form, name);
            } else if name.ends_with("_role_ids") {
                several_ids(form, name);
            } else {
                as_typed(form, &[*name]);
            }
        }
        prefill(form, "ticket_overclaim_permission", "ANY");
        as_typed(form, &[SECRET]);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        name_field_as(form, SECRET, "ticketInboundEmailSecret");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name.ends_with("_role_ids") {
            as_list(self.forms_mut(), name);
        }
        if name != ADDRESS {
            return true;
        }
        match Self::address_in(field_text(self.forms(), name)) {
            Ok(address) => {
                self.add_value(name, &address.unwrap_or_default());
                true
            }
            Err(why) => refuse(self.forms_mut(), name, why),
        }
    }
}
