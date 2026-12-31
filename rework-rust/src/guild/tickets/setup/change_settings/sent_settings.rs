//! The settings as sent, each checked.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::ActiveValue,
};

use crate::{
    formulaires::{TicketSettings, support_hours},
    setup::ticket_types,
};
use base_writing::{
    format::strings_in,
    sent_values::{number, text},
};
use entities_servers::guild::ActiveModel;

/// What the page sent, read field by field.
pub(super) struct Sent(pub(super) Value);

impl Sent {
    pub(super) fn get(&self, name: &str) -> Option<&Value> {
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
    pub(super) fn is_on(&self, name: &str) -> bool {
        self.get(name) == Some(&Value::Bool(true))
    }

    /// `usual` when what was sent is neither on nor off.
    fn switch(&self, name: &str, usual: bool) -> bool {
        self.get(name).and_then(Value::as_bool).unwrap_or(usual)
    }

    /// One of the values of `column`, else its usual one.
    fn one_of(&self, name: &str, column: &str) -> String {
        TicketSettings::one_of(column, self.get(name).and_then(Value::as_str))
    }

    /// A number within the limits of `column`.
    fn within(&self, name: &str, column: &str) -> i32 {
        TicketSettings::within(column, number(self.get(name)))
    }

    /// An objective, `None` for none.
    fn objective(&self, name: &str, column: &str) -> Option<i32> {
        TicketSettings::objective(column, number(self.get(name)))
    }

    /// A text cut to what `column` holds.
    fn short(&self, name: &str, column: &str) -> String {
        TicketSettings::cut_for(column, text(self.get(name))).to_string()
    }

    /// What `read` makes of a field, only when it was sent.
    pub(super) fn if_sent<T: Into<runique::sea_orm::Value>>(
        &self,
        name: &str,
        read: impl FnOnce(&Value) -> T,
    ) -> ActiveValue<T> {
        self.get(name).map_or(NotSet, |sent| Set(read(sent)))
    }
}

/// Where tickets open, who answers them, and what the panel and the first
/// message look like.
pub(super) fn with_looks(sent: &Sent) -> ActiveModel {
    let colour = |name: &str| TicketSettings::colour(sent.kept(name));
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
        ticket_embed_type: Set(sent.one_of("ticketEmbedType", "ticket_embed_type")),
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
        ticket_mode: Set(sent.one_of("ticketMode", "ticket_mode")),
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
pub(super) fn with_rules(sent: &Sent, changes: ActiveModel) -> ActiveModel {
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
            sent.within("ticketInactivityHours", "ticket_inactivity_hours")
        ),
        ticket_inactivity_message: Set(sent.text("ticketInactivityMessage")),
        ticket_staff_reminder_enabled: sent.if_sent("ticketStaffReminderEnabled", is_on),
        ticket_staff_reminder_minutes: sent.if_sent("ticketStaffReminderMinutes", |_| {
            sent.within(
                "ticketStaffReminderMinutes",
                "ticket_staff_reminder_minutes",
            )
        }),
        ticket_staff_reminder_target: sent.if_sent("ticketStaffReminderTarget", |_| {
            sent.one_of("ticketStaffReminderTarget", "ticket_staff_reminder_target")
        }),
        ticket_staff_reminder_channel_id: sent.if_sent("ticketStaffReminderChannelId", |id| {
            TicketSettings::reminder_channel(id.as_str().unwrap_or_default())
        }),
        ticket_satisfaction_comment_enabled: Set(
            sent.switch("ticketSatisfactionCommentEnabled", true)
        ),
        ticket_satisfaction_comment_question: Set(sent.short(
            "ticketSatisfactionCommentQuestion",
            "ticket_satisfaction_comment_question",
        )),
        ticket_satisfaction_comment_timeout: Set(sent.within(
            "ticketSatisfactionCommentTimeout",
            "ticket_satisfaction_comment_timeout",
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
        ticket_inbound_email_address: sent.if_sent("ticketInboundEmailAddress", |_| {
            let address = sent.short("ticketInboundEmailAddress", "ticket_inbound_email_address");
            (!address.is_empty()).then_some(address)
        }),
        ticket_recording_notice_enabled: sent
            .get("ticketRecordingNoticeEnabled")
            .and_then(Value::as_bool)
            .map_or(NotSet, Set),
        ticket_recording_notice_seconds: sent.if_sent("ticketRecordingNoticeSeconds", |_| {
            sent.within(
                "ticketRecordingNoticeSeconds",
                "ticket_recording_notice_seconds",
            )
        }),
        ticket_recording_notice_text: sent.if_sent("ticketRecordingNoticeText", |_| {
            let notice = sent.short("ticketRecordingNoticeText", "ticket_recording_notice_text");
            (!notice.is_empty()).then_some(notice)
        }),
        ..changes
    }
}

/// How many tickets a member opens, how many the staff takes, how soon they
/// are to be answered. The switch decides; the number is only its threshold.
pub(super) fn with_limits(sent: &Sent, changes: ActiveModel) -> ActiveModel {
    let ignored = sent.get("ticketQuotaStaffLoadBypassRoleIds");
    let ignored = ignored.map(|roles| strings_in(roles).map(str::to_string).collect::<Vec<_>>());
    ActiveModel {
        ticket_quota_open_enabled: Set(sent.is_on("ticketQuotaOpenEnabled")),
        ticket_quota_open_max: Set(sent.within("ticketQuotaOpenMax", "ticket_quota_open_max")),
        ticket_quota_cooldown_enabled: Set(sent.is_on("ticketQuotaCooldownEnabled")),
        ticket_quota_cooldown_minutes: Set(sent.within(
            "ticketQuotaCooldownMinutes",
            "ticket_quota_cooldown_minutes",
        )),
        ticket_quota_period_enabled: Set(sent.is_on("ticketQuotaPeriodEnabled")),
        ticket_quota_period_max: Set(sent.within("ticketQuotaPeriodMax", "ticket_quota_period_max")),
        ticket_quota_period_hours: Set(
            sent.within("ticketQuotaPeriodHours", "ticket_quota_period_hours")
        ),
        ticket_quota_staff_load_mode: Set(
            sent.one_of("ticketQuotaStaffLoadMode", "ticket_quota_staff_load_mode")
        ),
        ticket_quota_staff_load_max: Set(
            sent.within("ticketQuotaStaffLoadMax", "ticket_quota_staff_load_max")
        ),
        ticket_quota_staff_load_bypass_role_ids: Set(Some(ignored.unwrap_or_default())),
        ticket_quota_reopen_enabled: Set(sent.is_on("ticketQuotaReopenEnabled")),
        ticket_quota_reopen_max: Set(sent.within("ticketQuotaReopenMax", "ticket_quota_reopen_max")),
        ticket_sla_first_response_minutes: sent.if_sent("ticketSlaFirstResponseMinutes", |_| {
            sent.objective(
                "ticketSlaFirstResponseMinutes",
                "ticket_sla_first_response_minutes",
            )
        }),
        ticket_sla_resolution_hours: sent.if_sent("ticketSlaResolutionHours", |_| {
            sent.objective("ticketSlaResolutionHours", "ticket_sla_resolution_hours")
        }),
        ..changes
    }
}

/// What the bot does by itself, and what it keeps of a ticket: added later, each is left
/// as it is when it isn't sent.
pub(super) fn with_automations(sent: &Sent, changes: ActiveModel) -> ActiveModel {
    let is_on = |on: &Value| *on == Value::Bool(true);
    let is_not_off = |on: &Value| *on != Value::Bool(false);
    ActiveModel {
        ticket_auto_assign_enabled: sent.if_sent("ticketAutoAssignEnabled", is_on),
        ticket_inactivity_close_enabled: sent.if_sent("ticketInactivityCloseEnabled", is_on),
        ticket_ai_enabled: sent.if_sent("ticketAiEnabled", is_on),
        ticket_kb_suggest_enabled: sent.if_sent("ticketKbSuggestEnabled", is_on),
        ticket_transcript_skip_closed: sent.if_sent("ticketTranscriptSkipClosed", is_on),
        ticket_sla_alerts_enabled: sent.if_sent("ticketSlaAlertsEnabled", is_on),
        ticket_transcript_dm_opener: sent.if_sent("ticketTranscriptDmOpener", is_not_off),
        ticket_transcript_dm_staff: sent.if_sent("ticketTranscriptDmStaff", is_not_off),
        ticket_sla_escalate_priority: sent.if_sent("ticketSlaEscalatePriority", is_not_off),
        ticket_panel_show_types: Set(sent.get("ticketPanelShowTypes").is_none_or(is_not_off)),
        ticket_ai_auto_reply_enabled: sent.if_sent("ticketAiAutoReplyEnabled", is_on),
        ticket_support_hours: sent.if_sent("ticketSupportHours", support_hours),
        ticket_inactivity_close_hours: sent.if_sent("ticketInactivityCloseHours", |_| {
            sent.within(
                "ticketInactivityCloseHours",
                "ticket_inactivity_close_hours",
            )
        }),
        ticket_approvals_required: sent.if_sent("ticketApprovalsRequired", |_| {
            sent.within("ticketApprovalsRequired", "ticket_approvals_required")
        }),
        ticket_out_of_hours_mode: sent.if_sent("ticketOutOfHoursMode", |_| {
            sent.one_of("ticketOutOfHoursMode", "ticket_out_of_hours_mode")
        }),
        ticket_transcript_end: sent.if_sent("ticketTranscriptEnd", |_| {
            sent.one_of("ticketTranscriptEnd", "ticket_transcript_end")
        }),
        ticket_out_of_hours_message: sent.if_sent("ticketOutOfHoursMessage", |_| {
            sent.short("ticketOutOfHoursMessage", "ticket_out_of_hours_message")
        }),
        ..changes
    }
}
