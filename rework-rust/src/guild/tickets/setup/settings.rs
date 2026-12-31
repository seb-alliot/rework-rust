//! `GET /tickets/config`: how the support of the server is set up. These
//! are settings of the server itself, even inside a network.
use runique::sea_orm::DerivePartialModel;
use runique::{
    aliases::ADb,
    prelude::{Serialize, serde_json::Value, *},
    serde::Serializer,
};

use crate::enter;
use base_web::response::Failure;
use entities_servers::guild;
use guild_core::access::InGuild;

/// What the server keeps of its support, out of all its settings.
#[derive(DerivePartialModel, Serialize)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
pub struct TicketSettings {
    /// Read by the rules of the tickets, not by the page.
    #[serde(skip)]
    pub moderator_role_id: Option<String>,
    #[serde(skip)]
    pub timezone: String,
    /// Shown apart: not everyone reads it.
    #[serde(skip)]
    pub(crate) ticket_inbound_email_secret: Option<String>,
    pub ticket_reply_profiles: Option<Value>,
    pub ticket_recording_notice_enabled: bool,
    pub ticket_recording_notice_seconds: i32,
    pub ticket_recording_notice_text: Option<String>,
    pub ticket_sla_first_response_minutes: Option<i32>,
    pub ticket_sla_resolution_hours: Option<i32>,
    pub ticket_category_id: Option<String>,
    pub ticket_log_channel_id: Option<String>,
    pub ticket_staff_role_id: Option<String>,
    #[serde(serialize_with = "or_empty")]
    pub ticket_staff_role_ids: Option<Vec<String>>,
    #[serde(serialize_with = "or_empty")]
    pub ticket_supervisor_role_ids: Option<Vec<String>>,
    #[serde(serialize_with = "or_empty")]
    pub ticket_ping_role_ids: Option<Vec<String>>,
    pub ticket_channel_id: Option<String>,
    pub ticket_embed_title: String,
    pub ticket_embed_desc: String,
    pub ticket_embed_button_text: String,
    pub ticket_embed_color: String,
    pub ticket_embed_type: String,
    pub ticket_mode: String,
    pub ticket_dm_relay_channel_id: Option<String>,
    pub ticket_types: Option<Value>,
    pub ticket_form_enabled: bool,
    pub ticket_form_custom_fields: Option<Value>,
    pub ticket_embed_thumbnail: Option<String>,
    pub ticket_embed_image: Option<String>,
    pub ticket_embed_footer: Option<String>,
    pub ticket_embed_author_name: Option<String>,
    pub ticket_embed_author_icon: Option<String>,
    pub ticket_welcome_title: String,
    pub ticket_welcome_desc: String,
    pub ticket_welcome_color: String,
    pub ticket_welcome_thumbnail: Option<String>,
    pub ticket_welcome_image: Option<String>,
    pub ticket_welcome_footer: String,
    pub ticket_allow_overclaim: bool,
    pub ticket_overclaim_permission: String,
    pub ticket_auto_claim_on_reply: bool,
    pub ticket_inactivity_enabled: bool,
    pub ticket_inactivity_hours: i32,
    pub ticket_inactivity_message: String,
    pub ticket_staff_reminder_enabled: bool,
    pub ticket_staff_reminder_minutes: i32,
    pub ticket_staff_reminder_target: String,
    pub ticket_staff_reminder_channel_id: Option<String>,
    pub ticket_satisfaction_comment_enabled: bool,
    pub ticket_satisfaction_comment_question: String,
    pub ticket_satisfaction_comment_timeout: i32,
    pub ticket_satisfaction_log_channel_id: Option<String>,
    pub ticket_satisfaction_log_anonymous: bool,
    pub ticket_lock_until_claim: bool,
    pub ticket_approval_enabled: bool,
    pub ticket_approval_channel_id: Option<String>,
    pub ticket_archive_category_id: Option<String>,
    pub ticket_archive_keep_opener_view: bool,
    pub ticket_history_panel_enabled: bool,
    pub ticket_self_reopen_enabled: bool,
    pub ticket_self_delete_enabled: bool,
    pub ticket_quota_open_enabled: bool,
    pub ticket_quota_open_max: i32,
    pub ticket_quota_cooldown_enabled: bool,
    pub ticket_quota_cooldown_minutes: i32,
    pub ticket_quota_period_enabled: bool,
    pub ticket_quota_period_max: i32,
    pub ticket_quota_period_hours: i32,
    pub ticket_quota_staff_load_mode: String,
    pub ticket_quota_staff_load_max: i32,
    #[serde(serialize_with = "or_empty")]
    pub ticket_quota_staff_load_bypass_role_ids: Option<Vec<String>>,
    pub ticket_quota_reopen_enabled: bool,
    pub ticket_quota_reopen_max: i32,
    pub ticket_web_form_enabled: bool,
    pub ticket_web_slug: Option<String>,
    pub ticket_inbound_email_enabled: bool,
    pub ticket_inbound_email_address: Option<String>,
    pub ticket_auto_assign_enabled: bool,
    pub ticket_inactivity_close_enabled: bool,
    pub ticket_inactivity_close_hours: i32,
    pub ticket_support_hours: Option<Value>,
    pub ticket_out_of_hours_mode: String,
    pub ticket_out_of_hours_message: String,
    pub ticket_ai_enabled: bool,
    pub ticket_ai_auto_reply_enabled: bool,
    pub ticket_kb_suggest_enabled: bool,
    pub ticket_approvals_required: i32,
    pub ticket_transcript_end: String,
    pub ticket_transcript_skip_closed: bool,
    pub ticket_transcript_dm_opener: bool,
    pub ticket_transcript_dm_staff: bool,
    pub ticket_panel_show_types: bool,
    pub ticket_sla_alerts_enabled: bool,
    pub ticket_sla_escalate_priority: bool,
}

impl TicketSettings {
    pub async fn of(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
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
