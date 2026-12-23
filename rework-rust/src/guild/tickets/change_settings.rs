//! `PATCH /tickets/config`: saves how the support of the server is set up.
//! The page sends every setting at once: most of those left out go back to
//! their usual value, as the bot does; the ones added later stay as they are.
//! The panel members open a ticket from is sent again by another route, which
//! the bot answers.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::ActiveValue;

use super::{enter, ticket_types};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        crypto::{hex, random_bytes},
        db::read_column,
        format::strings_in,
        request::JsonBody,
        response::Failure,
        sent_values::{cut, number, text},
        whole_row::whole_row,
    },
    entities::guild::{ActiveModel, Column, Entity},
    guild::{access::Own, save},
    routes::bot_rust::live_updates::{TICKETS, tell_pages},
};

const USUAL_COLOUR: &str = "#5865F2";
const MINUTES_IN_A_WEEK: f64 = 7.0 * 24.0 * 60.0;
const HOURS_IN_A_MONTH: f64 = 30.0 * 24.0;

/// The names an address of Kotbo's own could take.
const RESERVED_NAMES: [&str; 13] = [
    "kotbo",
    "admin",
    "api",
    "www",
    "dashboard",
    "support",
    "help",
    "aide",
    "login",
    "static",
    "assets",
    "discord",
    "staff-kotbo",
];

/// What the page sent, read field by field.
struct Sent(Value);

impl Sent {
    fn get(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }

    /// A text as it was sent, `None` when it is empty.
    fn kept(&self, name: &str) -> Option<String> {
        let sent = self.get(name).and_then(Value::as_str);
        sent.filter(|text| !text.is_empty()).map(str::to_string)
    }

    /// The same, empty when there is none: the bot then writes its usual text
    /// in the language of the server.
    fn text(&self, name: &str) -> String {
        self.kept(name).unwrap_or_default()
    }

    /// On only when it was turned on.
    fn is_on(&self, name: &str) -> bool {
        self.get(name) == Some(&Value::Bool(true))
    }

    /// `usual` when what was sent is neither on nor off.
    fn switch(&self, name: &str, usual: bool) -> bool {
        self.get(name).and_then(Value::as_bool).unwrap_or(usual)
    }

    /// One of the values `known`, else the first of them.
    fn one_of(&self, name: &str, known: &[&str]) -> String {
        let sent = self.get(name).and_then(Value::as_str);
        let chosen = known.iter().find(|known| Some(**known) == sent);
        ToString::to_string(chosen.unwrap_or(&known[0]))
    }

    /// A limit of at least 1: one of 0 would close the feature without a word,
    /// which its switch is for.
    fn limit(&self, name: &str, usual: i32, most: f64) -> i32 {
        number(self.get(name)).map_or(usual, |number| number.floor().clamp(1.0, most) as i32)
    }

    /// A length of time brought back within `least` and `most`.
    fn seconds(&self, name: &str, usual: i32, least: f64, most: f64) -> i32 {
        number(self.get(name)).map_or(usual, |number| number.clamp(least, most) as i32)
    }

    /// An objective, `None` for none.
    fn target(&self, name: &str, most: f64) -> Option<i32> {
        number(self.get(name))
            .map(f64::trunc)
            .filter(|number| *number > 0.0)
            .map(|number| number.min(most) as i32)
    }

    /// What `read` makes of a field, only when it was sent.
    fn if_sent<T: Into<sea_orm::Value>>(
        &self,
        name: &str,
        read: impl FnOnce(&Value) -> T,
    ) -> ActiveValue<T> {
        self.get(name).map_or(NotSet, |sent| Set(read(sent)))
    }
}

pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member).await?;
    // The section's own rules can't open this to a role.
    if !member.access.can_manage_settings() {
        let why = t("api.ticket_settings_admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }

    let sent = Sent(body);
    let address = text(sent.get("ticketWebSlug")).to_lowercase();
    if !address.is_empty() {
        check_address(db, guild_id, &address).await?;
    }
    let secret = mail_secret(db, guild_id, &sent).await?;
    let changes = ActiveModel {
        ticket_web_slug: sent.if_sent("ticketWebSlug", |_| {
            (!address.is_empty()).then(|| address.clone())
        }),
        ticket_inbound_email_secret: secret,
        ..with_limits(&sent, with_rules(&sent, with_looks(&sent)))
    };

    save(db, guild_id, changes).await?;
    forget_server_at_once(&engine, guild_id).await;
    tell_pages(guild_id, TICKETS);
    let server = Entity::find_by_id(guild_id.to_string()).one(db).await?;
    // The bot answers with everything it knows of the server.
    let config = server.as_ref().map(whole_row);
    Ok(Json(json!({ "success": true, "config": config })).into_response())
}

/// Refuses an address of the form that can't be one, or that another server
/// took.
async fn check_address(db: &ADb, guild_id: &str, address: &str) -> Result<(), Failure> {
    let is_written_right = (3..=40).contains(&address.len())
        && address.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
        // It would be taken for a Discord identifier.
        && !address.bytes().all(|byte| byte.is_ascii_digit());
    if !is_written_right || RESERVED_NAMES.contains(&address) {
        let why = t("api.ticket_address_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let taken = Entity::find()
        .filter(Column::TicketWebSlug.eq(address))
        .filter(Column::Id.ne(guild_id))
        .count(db)
        .await?;
    if taken > 0 {
        let why = t("api.ticket_address_taken");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    Ok(())
}

/// What proves a mail comes from the server's own relay. Mails are never taken
/// without one: the one kept, or a new one.
async fn mail_secret(
    db: &ADb,
    guild_id: &str,
    sent: &Sent,
) -> Result<ActiveValue<Option<String>>, Failure> {
    let is_on = sent.is_on("ticketInboundEmailEnabled");
    if !is_on && sent.get("ticketInboundEmailSecret").is_none() {
        return Ok(NotSet);
    }
    let written = cut(text(sent.get("ticketInboundEmailSecret")), 120);
    if !written.is_empty() {
        return Ok(Set(Some(written.to_string())));
    }
    if !is_on {
        return Ok(Set(None));
    }
    let known = read_column::<Entity, Option<String>>(
        db,
        Column::TicketInboundEmailSecret,
        (Column::Id, guild_id),
    )
    .await?;
    if let Some(known) = known.flatten().filter(|known| !known.is_empty()) {
        return Ok(Set(Some(known)));
    }
    let secret = random_bytes::<24>().map(|bytes| format!("ies_{}", hex(&bytes)));
    let secret = secret.ok_or_else(|| {
        let why = t("api.ticket_settings_failed");
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
    })?;
    Ok(Set(Some(secret)))
}

/// Where tickets open, who answers them, and what the panel and the first
/// message look like.
fn with_looks(sent: &Sent) -> ActiveModel {
    let colour = |name: &str| sent.kept(name).unwrap_or_else(|| USUAL_COLOUR.to_string());
    let roles = |name: &str| sent.if_sent(name, |roles| Some(ticket_types::roles(Some(roles))));
    ActiveModel {
        ticket_category_id: Set(sent.kept("ticketCategoryId")),
        ticket_log_channel_id: Set(sent.kept("ticketLogChannelId")),
        ticket_staff_role_id: Set(sent.kept("ticketStaffRoleId")),
        ticket_staff_role_ids: roles("ticketStaffRoleIds"),
        ticket_supervisor_role_ids: roles("ticketSupervisorRoleIds"),
        ticket_ping_role_ids: roles("ticketPingRoleIds"),
        ticket_channel_id: Set(sent.kept("ticketChannelId")),
        ticket_embed_title: Set(sent.text("ticketEmbedTitle")),
        ticket_embed_desc: Set(sent.text("ticketEmbedDesc")),
        ticket_embed_button_text: Set(sent.text("ticketEmbedButtonText")),
        ticket_embed_color: Set(colour("ticketEmbedColor")),
        ticket_embed_type: Set(sent.one_of("ticketEmbedType", &["BUTTONS", "DROPDOWN"])),
        ticket_embed_thumbnail: Set(sent.kept("ticketEmbedThumbnail")),
        ticket_embed_image: Set(sent.kept("ticketEmbedImage")),
        ticket_embed_footer: Set(sent.kept("ticketEmbedFooter")),
        ticket_embed_author_name: Set(sent.kept("ticketEmbedAuthorName")),
        ticket_embed_author_icon: Set(sent.kept("ticketEmbedAuthorIcon")),
        ticket_welcome_title: Set(sent.text("ticketWelcomeTitle")),
        ticket_welcome_desc: Set(sent.text("ticketWelcomeDesc")),
        ticket_welcome_color: Set(colour("ticketWelcomeColor")),
        ticket_welcome_thumbnail: Set(sent.kept("ticketWelcomeThumbnail")),
        ticket_welcome_image: Set(sent.kept("ticketWelcomeImage")),
        ticket_welcome_footer: Set(sent.text("ticketWelcomeFooter")),
        ticket_mode: Set(sent.one_of("ticketMode", &["CHANNEL", "DM", "THREAD"])),
        ticket_dm_relay_channel_id: Set(sent.kept("ticketDmRelayChannelId")),
        ticket_form_enabled: Set(sent.switch("ticketFormEnabled", true)),
        ticket_form_custom_fields: Set(sent
            .get("ticketFormCustomFields")
            .filter(|fields| !fields.is_null())
            .cloned()),
        ticket_types: sent.if_sent("ticketTypes", ticket_types::types),
        ticket_reply_profiles: sent.if_sent("ticketReplyProfiles", |profiles| {
            Some(ticket_types::profiles(profiles))
        }),
        ..Default::default()
    }
}

/// How a ticket lives: who takes it, what reminds of it, what is kept of it.
fn with_rules(sent: &Sent, changes: ActiveModel) -> ActiveModel {
    let is_on = |on: &Value| *on == Value::Bool(true);
    ActiveModel {
        ticket_allow_overclaim: Set(sent.switch("ticketAllowOverclaim", true)),
        ticket_overclaim_permission: Set(sent
            .get("ticketOverclaimPermission")
            .and_then(Value::as_str)
            .unwrap_or("ANY")
            .to_string()),
        ticket_auto_claim_on_reply: Set(sent.is_on("ticketAutoClaimOnReply")),
        ticket_inactivity_enabled: Set(sent.is_on("ticketInactivityEnabled")),
        ticket_inactivity_hours: Set(
            number(sent.get("ticketInactivityHours")).map_or(24, |hours| hours as i32)
        ),
        ticket_inactivity_message: Set(sent.text("ticketInactivityMessage")),
        ticket_staff_reminder_enabled: sent.if_sent("ticketStaffReminderEnabled", is_on),
        ticket_staff_reminder_minutes: sent.if_sent("ticketStaffReminderMinutes", |_| {
            sent.limit("ticketStaffReminderMinutes", 60, MINUTES_IN_A_WEEK)
        }),
        ticket_staff_reminder_target: sent.if_sent("ticketStaffReminderTarget", |_| {
            let known = ["TICKET", "DASHBOARD", "CHANNEL"];
            sent.one_of("ticketStaffReminderTarget", &known)
        }),
        // The channel may be on another server, the staff's.
        ticket_staff_reminder_channel_id: sent.if_sent("ticketStaffReminderChannelId", |id| {
            let id = id.as_str().unwrap_or_default();
            let is_id = (15..=25).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
            is_id.then(|| id.to_string())
        }),
        ticket_satisfaction_comment_enabled: Set(
            sent.switch("ticketSatisfactionCommentEnabled", true)
        ),
        ticket_satisfaction_comment_question: Set(cut(
            text(sent.get("ticketSatisfactionCommentQuestion")),
            200,
        )
        .to_string()),
        ticket_satisfaction_comment_timeout: Set(sent.seconds(
            "ticketSatisfactionCommentTimeout",
            120,
            30.0,
            900.0,
        )),
        ticket_satisfaction_log_channel_id: Set(sent.kept("ticketSatisfactionLogChannelId")),
        ticket_satisfaction_log_anonymous: Set(sent.is_on("ticketSatisfactionLogAnonymous")),
        ticket_lock_until_claim: Set(sent.is_on("ticketLockUntilClaim")),
        ticket_approval_enabled: Set(sent.is_on("ticketApprovalEnabled")),
        ticket_approval_channel_id: Set(sent.kept("ticketApprovalChannelId")),
        ticket_archive_category_id: Set(sent.kept("ticketArchiveCategoryId")),
        ticket_archive_keep_opener_view: Set(sent.is_on("ticketArchiveKeepOpenerView")),
        // On unless turned off.
        ticket_history_panel_enabled: Set(sent.switch("ticketHistoryPanelEnabled", true)),
        ticket_self_reopen_enabled: Set(sent.switch("ticketSelfReopenEnabled", true)),
        ticket_self_delete_enabled: Set(sent.is_on("ticketSelfDeleteEnabled")),
        ticket_web_form_enabled: sent.if_sent("ticketWebFormEnabled", is_on),
        ticket_inbound_email_enabled: sent.if_sent("ticketInboundEmailEnabled", is_on),
        ticket_inbound_email_address: sent.if_sent("ticketInboundEmailAddress", |address| {
            let address = cut(text(Some(address)), 160);
            (!address.is_empty()).then(|| address.to_string())
        }),
        ticket_recording_notice_enabled: sent
            .get("ticketRecordingNoticeEnabled")
            .and_then(Value::as_bool)
            .map_or(NotSet, Set),
        ticket_recording_notice_seconds: sent.if_sent("ticketRecordingNoticeSeconds", |_| {
            sent.seconds("ticketRecordingNoticeSeconds", 10, 5.0, 30.0)
        }),
        ticket_recording_notice_text: sent.if_sent("ticketRecordingNoticeText", |notice| {
            let notice = cut(text(Some(notice)), 3000);
            (!notice.is_empty()).then(|| notice.to_string())
        }),
        ..changes
    }
}

/// How many tickets a member opens, how many the staff takes, how soon they
/// are to be answered. The switch decides; the number is only its threshold.
fn with_limits(sent: &Sent, changes: ActiveModel) -> ActiveModel {
    let ignored = sent.get("ticketQuotaStaffLoadBypassRoleIds");
    let ignored = ignored.map(|roles| strings_in(roles).map(str::to_string).collect::<Vec<_>>());
    ActiveModel {
        ticket_quota_open_enabled: Set(sent.is_on("ticketQuotaOpenEnabled")),
        ticket_quota_open_max: Set(sent.limit("ticketQuotaOpenMax", 1, 50.0)),
        ticket_quota_cooldown_enabled: Set(sent.is_on("ticketQuotaCooldownEnabled")),
        ticket_quota_cooldown_minutes: Set(sent.limit(
            "ticketQuotaCooldownMinutes",
            30,
            MINUTES_IN_A_WEEK,
        )),
        ticket_quota_period_enabled: Set(sent.is_on("ticketQuotaPeriodEnabled")),
        ticket_quota_period_max: Set(sent.limit("ticketQuotaPeriodMax", 5, 500.0)),
        ticket_quota_period_hours: Set(sent.limit("ticketQuotaPeriodHours", 24, HOURS_IN_A_MONTH)),
        ticket_quota_staff_load_mode: Set(
            sent.one_of("ticketQuotaStaffLoadMode", &["OFF", "WARN", "BLOCK"])
        ),
        ticket_quota_staff_load_max: Set(sent.limit("ticketQuotaStaffLoadMax", 5, 200.0)),
        ticket_quota_staff_load_bypass_role_ids: Set(Some(ignored.unwrap_or_default())),
        ticket_quota_reopen_enabled: Set(sent.is_on("ticketQuotaReopenEnabled")),
        ticket_quota_reopen_max: Set(sent.limit("ticketQuotaReopenMax", 3, 50.0)),
        ticket_sla_first_response_minutes: sent.if_sent("ticketSlaFirstResponseMinutes", |_| {
            sent.target("ticketSlaFirstResponseMinutes", MINUTES_IN_A_WEEK)
        }),
        ticket_sla_resolution_hours: sent.if_sent("ticketSlaResolutionHours", |_| {
            sent.target("ticketSlaResolutionHours", HOURS_IN_A_MONTH)
        }),
        ..changes
    }
}
