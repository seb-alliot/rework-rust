//! `GET /appeals/config`: how the server takes appeals, with the form their
//! authors fill in.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::enter;
use base::common::{web::response::Failure, writing::format::iso_date};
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
    let Some(saved) = saved else {
        return Ok(Json(json!({ "config": null })).into_response());
    };
    let config = settings_as_json(db, &saved).await?;
    Ok(Json(json!({ "config": config })).into_response())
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
    pub appealable_types: Vec<String>,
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
    pub appeal_verification_level: String,
    #[serde(rename = "notifyOnBanDM")]
    pub notify_on_ban_dm: bool,
    pub welcome_text: Option<String>,
    pub accept_message: Option<String>,
    pub deny_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub form: Value,
}

/// The settings as the page reads them.
pub(super) async fn settings_as_json(
    db: &ADb,
    saved: &settings::Model,
) -> Result<ShownSettings, DbErr> {
    let form = match saved.form_id.as_deref() {
        Some(form_id) => form_shown(db, form_id).await?,
        None => Value::Null,
    };
    let types = saved.appealable_types.as_deref().unwrap_or_default();
    let types: Vec<&str> = types.iter().map(|kind| kind.db_value()).collect();
    Ok(ShownSettings {
        id: saved.id.clone(),
        guild_id: saved.guild_id.clone(),
        enabled: saved.enabled,
        form_id: saved.form_id.clone(),
        staff_channel_id: saved.staff_channel_id.clone(),
        invite_channel_id: saved.invite_channel_id.clone(),
        cooldown_days: saved.cooldown_days,
        appealable_types: types.clone().into_iter().map(String::from).collect(),
        max_sanctions_per_appeal: saved.max_sanctions_per_appeal,
        appeal_window_days: saved.appeal_window_days,
        cooldown_by_type: saved.cooldown_by_type.clone(),
        form_id_by_type: saved.form_id_by_type.clone(),
        notify_on_sanction_dm: saved.notify_on_sanction_dm,
        exclude_issuing_moderator: saved.exclude_issuing_moderator,
        notify_issuing_moderator: saved.notify_issuing_moderator,
        appeal_verification: saved.appeal_verification,
        appeal_save_ip: saved.appeal_save_ip,
        appeal_save_device: saved.appeal_save_device,
        appeal_verification_level: saved.appeal_verification_level.db_value().to_string(),
        notify_on_ban_dm: saved.notify_on_ban_dm,
        welcome_text: saved.welcome_text.clone(),
        accept_message: saved.accept_message.clone(),
        deny_message: saved.deny_message.clone(),
        created_at: iso_date(&saved.created_at),
        updated_at: iso_date(&saved.updated_at),
        form: form.clone(),
    })
}

/// A form as read: id, name, structure, theme, custom CSS.
type FormRead = (String, String, Value, Option<Value>, Option<String>);

/// What the page shows of the form; `null` when it is gone.
async fn form_shown(db: &ADb, form_id: &str) -> Result<Value, DbErr> {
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
        form.map_or(Value::Null, |(id, name, structure, theme, custom_css)| {
            json!({
                "id": id,
                "name": name,
                "structure": structure,
                "theme": theme,
                "customCss": custom_css,
            })
        }),
    )
}
