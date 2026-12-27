//! `GET /appeals/config`: how the server takes appeals, with the form their
//! authors fill in.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};

use super::enter;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_questionnaires::custom_form as form;
use entities_sanctions::ban_appeal_config as settings;
use guild_core::access::InGuild;

/// `null` on a server that never set its appeals up.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    // Each server of a network keeps its own settings.
    let saved = settings::Entity::find()
        .filter(settings::Column::GuildId.eq(member.guild_id.as_str()))
        .one(db)
        .await?;
    let config = match saved {
        Some(saved) => Some(shown_settings(db, saved).await?),
        None => None,
    };
    Ok(Json(ConfigAnswer { config }).into_response())
}

#[derive(Serialize)]
struct ConfigAnswer {
    config: Option<ShownSettings>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings {
    pub id: String,
    pub guild_id: String,
    pub enabled: bool,
    pub form_id: Option<String>,
    pub staff_channel_id: Option<String>,
    pub invite_channel_id: Option<String>,
    pub cooldown_days: i32,
    pub appealable_types: Vec<&'static str>,
    pub max_sanctions_per_appeal: i32,
    pub appeal_window_days: Option<i32>,
    pub cooldown_by_type: Option<Value>,
    pub form_id_by_type: Option<Value>,
    #[serde(rename = "notifyOnSanctionDM")]
    pub notify_on_sanction_dm: bool,
    pub exclude_issuing_moderator: bool,
    pub notify_issuing_moderator: bool,
    pub appeal_verification: bool,
    pub appeal_save_ip: bool,
    pub appeal_save_device: bool,
    pub appeal_verification_level: &'static str,
    #[serde(rename = "notifyOnBanDM")]
    pub notify_on_ban_dm: bool,
    pub welcome_text: Option<String>,
    pub accept_message: Option<String>,
    pub deny_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// `null` when it is gone.
    pub form: Option<ShownForm>,
}

/// The form the authors of the appeals fill in.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownForm {
    pub id: String,
    pub name: String,
    pub structure: Value,
    pub theme: Option<Value>,
    pub custom_css: Option<String>,
}

/// The settings as the page reads them.
pub(super) async fn shown_settings(
    db: &ADb,
    saved: settings::Model,
) -> Result<ShownSettings, DbErr> {
    let form = match saved.form_id.as_deref() {
        Some(form_id) => form_shown(db, form_id).await?,
        None => None,
    };
    let types = saved.appealable_types.as_deref().unwrap_or_default();
    Ok(ShownSettings {
        id: saved.id,
        guild_id: saved.guild_id,
        enabled: saved.enabled,
        form_id: saved.form_id,
        staff_channel_id: saved.staff_channel_id,
        invite_channel_id: saved.invite_channel_id,
        cooldown_days: saved.cooldown_days,
        appealable_types: types.iter().map(|kind| kind.db_value()).collect(),
        max_sanctions_per_appeal: saved.max_sanctions_per_appeal,
        appeal_window_days: saved.appeal_window_days,
        cooldown_by_type: saved.cooldown_by_type,
        form_id_by_type: saved.form_id_by_type,
        notify_on_sanction_dm: saved.notify_on_sanction_dm,
        exclude_issuing_moderator: saved.exclude_issuing_moderator,
        notify_issuing_moderator: saved.notify_issuing_moderator,
        appeal_verification: saved.appeal_verification,
        appeal_save_ip: saved.appeal_save_ip,
        appeal_save_device: saved.appeal_save_device,
        appeal_verification_level: saved.appeal_verification_level.db_value(),
        notify_on_ban_dm: saved.notify_on_ban_dm,
        welcome_text: saved.welcome_text,
        accept_message: saved.accept_message,
        deny_message: saved.deny_message,
        created_at: iso_date(&saved.created_at),
        updated_at: iso_date(&saved.updated_at),
        form,
    })
}

/// A form as read: id, name, structure, theme, custom CSS.
type FormRead = (String, String, Value, Option<Value>, Option<String>);

/// What the page shows of the form; `None` when it is gone.
async fn form_shown(db: &ADb, form_id: &str) -> Result<Option<ShownForm>, DbErr> {
    let form: Option<FormRead> = form::Entity::find_by_id(form_id)
        .select_only()
        .columns([
            form::Column::Id,
            form::Column::Name,
            form::Column::Structure,
            form::Column::Theme,
            form::Column::CustomCss,
        ])
        .into_tuple()
        .one(db)
        .await?;
    Ok(
        form.map(|(id, name, structure, theme, custom_css)| ShownForm {
            id,
            name,
            structure,
            theme,
            custom_css,
        }),
    )
}
