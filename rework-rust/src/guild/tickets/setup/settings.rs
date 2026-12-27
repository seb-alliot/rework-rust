//! `GET /tickets/config`: how the support of the server is set up. These
//! are settings of the server itself, even inside a network.
use runique::{
    prelude::{Serialize, serde_json::Value, *},
    serde::Serializer,
    utils::aliases::ADb,
};
use sea_orm::DerivePartialModel;

use crate::enter;
use base_web::response::Failure;
use entities_servers::guild;
use guild_core::access::InGuild;

/// What the server keeps of its support, out of all its settings.
#[derive(DerivePartialModel, Serialize)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
pub(crate) struct TicketSettings {
    /// Shown apart: not everyone reads it.
    #[serde(skip)]
    ticket_inbound_email_secret: Option<String>,
    ticket_reply_profiles: Option<Value>,
    ticket_recording_notice_enabled: bool,
    ticket_recording_notice_seconds: i32,
    ticket_recording_notice_text: Option<String>,
    pub(crate) ticket_sla_first_response_minutes: Option<i32>,
    pub(crate) ticket_sla_resolution_hours: Option<i32>,
    ticket_category_id: Option<String>,
    ticket_log_channel_id: Option<String>,
    ticket_staff_role_id: Option<String>,
    #[serde(serialize_with = "or_empty")]
    ticket_staff_role_ids: Option<Vec<String>>,
    #[serde(serialize_with = "or_empty")]
    ticket_supervisor_role_ids: Option<Vec<String>>,
    #[serde(serialize_with = "or_empty")]
    ticket_ping_role_ids: Option<Vec<String>>,
    ticket_channel_id: Option<String>,
    ticket_embed_title: String,
    ticket_embed_desc: String,
    ticket_embed_button_text: String,
    ticket_embed_color: String,
    ticket_embed_type: String,
    ticket_mode: String,
    ticket_dm_relay_channel_id: Option<String>,
    ticket_types: Option<Value>,
    ticket_form_enabled: bool,
    ticket_form_custom_fields: Option<Value>,
    ticket_embed_thumbnail: Option<String>,
    ticket_embed_image: Option<String>,
    ticket_embed_footer: Option<String>,
    ticket_embed_author_name: Option<String>,
    ticket_embed_author_icon: Option<String>,
    ticket_welcome_title: String,
    ticket_welcome_desc: String,
    ticket_welcome_color: String,
    ticket_welcome_thumbnail: Option<String>,
    ticket_welcome_image: Option<String>,
    ticket_welcome_footer: String,
    ticket_allow_overclaim: bool,
    ticket_overclaim_permission: String,
    ticket_auto_claim_on_reply: bool,
    ticket_inactivity_enabled: bool,
    ticket_inactivity_hours: i32,
    ticket_inactivity_message: String,
    ticket_staff_reminder_enabled: bool,
    ticket_staff_reminder_minutes: i32,
    ticket_staff_reminder_target: String,
    ticket_staff_reminder_channel_id: Option<String>,
    ticket_satisfaction_comment_enabled: bool,
    ticket_satisfaction_comment_question: String,
    ticket_satisfaction_comment_timeout: i32,
    ticket_satisfaction_log_channel_id: Option<String>,
    ticket_satisfaction_log_anonymous: bool,
    ticket_lock_until_claim: bool,
    ticket_approval_enabled: bool,
    ticket_approval_channel_id: Option<String>,
    ticket_archive_category_id: Option<String>,
    ticket_archive_keep_opener_view: bool,
    ticket_history_panel_enabled: bool,
    ticket_self_reopen_enabled: bool,
    ticket_self_delete_enabled: bool,
    ticket_quota_open_enabled: bool,
    ticket_quota_open_max: i32,
    ticket_quota_cooldown_enabled: bool,
    ticket_quota_cooldown_minutes: i32,
    ticket_quota_period_enabled: bool,
    ticket_quota_period_max: i32,
    ticket_quota_period_hours: i32,
    ticket_quota_staff_load_mode: String,
    ticket_quota_staff_load_max: i32,
    #[serde(serialize_with = "or_empty")]
    ticket_quota_staff_load_bypass_role_ids: Option<Vec<String>>,
    ticket_quota_reopen_enabled: bool,
    ticket_quota_reopen_max: i32,
    ticket_web_form_enabled: bool,
    ticket_web_slug: Option<String>,
    ticket_inbound_email_enabled: bool,
    ticket_inbound_email_address: Option<String>,
    ticket_auto_assign_enabled: bool,
    ticket_inactivity_close_enabled: bool,
    ticket_inactivity_close_hours: i32,
    ticket_support_hours: Option<Value>,
    ticket_out_of_hours_mode: String,
    ticket_out_of_hours_message: String,
    ticket_ai_enabled: bool,
    ticket_ai_auto_reply_enabled: bool,
    ticket_kb_suggest_enabled: bool,
    ticket_approvals_required: i32,
    ticket_transcript_end: String,
    ticket_transcript_skip_closed: bool,
    ticket_transcript_dm_opener: bool,
    ticket_transcript_dm_staff: bool,
    ticket_panel_show_types: bool,
    ticket_sla_alerts_enabled: bool,
    ticket_sla_escalate_priority: bool,
}

impl TicketSettings {
    pub(crate) async fn of(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }
}

/// The settings as the page reads them, empty for a server the database doesn't know.
#[derive(Serialize)]
pub(crate) struct ShownSettings<'a> {
    #[serde(flatten)]
    settings: Option<&'a TicketSettings>,
    #[serde(flatten)]
    relay: Option<Relay<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Relay<'a> {
    ticket_inbound_email_secret: Option<&'a str>,
}

/// The settings of `server` for `member`. The secret of the mail relay is only for those
/// who may change them.
pub(crate) fn shown_settings<'a>(
    server: Option<&'a TicketSettings>,
    member: &InGuild,
) -> ShownSettings<'a> {
    let can_change = member.access.can_manage_settings();
    ShownSettings {
        settings: server,
        relay: server.map(|server| Relay {
            ticket_inbound_email_secret: server
                .ticket_inbound_email_secret
                .as_deref()
                .filter(|_| can_change),
        }),
    }
}

/// A list never written reads as an empty one.
fn or_empty<S: Serializer>(list: &Option<Vec<String>>, serializer: S) -> Result<S::Ok, S::Error> {
    list.as_deref().unwrap_or_default().serialize(serializer)
}

/// `GET /tickets/config`: the settings as they are, not wrapped in anything.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let server = TicketSettings::of(db, &member.guild_id).await?;
    Ok(Json(shown_settings(server.as_ref(), &member)).into_response())
}
