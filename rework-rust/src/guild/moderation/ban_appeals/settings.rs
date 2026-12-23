//! `GET /appeals/config`: how the server takes appeals, with the form their
//! authors fill in.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::{ban_appeal_config as settings, custom_form as form},
    guild::access::InGuild,
};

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
    let config = shown(db, &saved).await?;
    Ok(Json(json!({ "config": config })).into_response())
}

/// The settings as the page reads them.
pub(super) async fn shown(db: &ADb, saved: &settings::Model) -> Result<Value, DbErr> {
    let form = match saved.form_id.as_deref() {
        Some(form_id) => form_shown(db, form_id).await?,
        None => Value::Null,
    };
    let types = saved.appealable_types.as_deref().unwrap_or_default();
    let types: Vec<&str> = types.iter().map(|kind| kind.db_value()).collect();
    Ok(json!({
        "id": saved.id,
        "guildId": saved.guild_id,
        "enabled": saved.enabled,
        "formId": saved.form_id,
        "staffChannelId": saved.staff_channel_id,
        "inviteChannelId": saved.invite_channel_id,
        "cooldownDays": saved.cooldown_days,
        "appealableTypes": types,
        "maxSanctionsPerAppeal": saved.max_sanctions_per_appeal,
        "appealWindowDays": saved.appeal_window_days,
        "cooldownByType": saved.cooldown_by_type,
        "formIdByType": saved.form_id_by_type,
        "notifyOnSanctionDM": saved.notify_on_sanction_dm,
        "excludeIssuingModerator": saved.exclude_issuing_moderator,
        "notifyIssuingModerator": saved.notify_issuing_moderator,
        "appealVerification": saved.appeal_verification,
        "appealSaveIp": saved.appeal_save_ip,
        "appealSaveDevice": saved.appeal_save_device,
        "appealVerificationLevel": saved.appeal_verification_level.db_value(),
        "notifyOnBanDM": saved.notify_on_ban_dm,
        "welcomeText": saved.welcome_text,
        "acceptMessage": saved.accept_message,
        "denyMessage": saved.deny_message,
        "createdAt": iso_date(&saved.created_at),
        "updatedAt": iso_date(&saved.updated_at),
        "form": form,
    }))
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
