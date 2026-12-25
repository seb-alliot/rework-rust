//! The settings of the server, as the page of the tags writes them
//! (`pages::dashboard::security::tag_automod`).
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};
use sea_orm::TransactionTrait;

use super::{note, tell_changed};
use crate::formulaires::{TagAutomodSettings, tag_sanctions::MILDEST_ACTION};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::create_or_change,
        web::response::Failure,
        writing::format::{iso_date, merged},
    },
};
use entities_protection::tag_automod_config::{ActiveModel, Column, Model};
use form_shared::{save_in_row, settings_parts::names_saved, why_refused};
use guild_core::access::InGuild;

/// Saves the part of the settings the page `sent`. Whoever calls it has checked the
/// rights of the member, as for `change`.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: TagAutomodSettings,
    request: &Page,
) -> Result<(), Failure> {
    // The settings name channels and roles of this server: they stay its own
    // in a network.
    let guild_id = member.guild_id.as_str();
    save_in_row(
        sent.forms_mut(),
        TagAutomodSettings::NAME,
        "guild_id",
        guild_id,
    );
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    let written = names_saved::<TagAutomodSettings>(form.forms()).join(", ");

    // `save` changes a row: it is made for a server that never saved any.
    let transaction = engine.db.begin().await?;
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        ..Default::default()
    };
    create_or_change(&transaction, row, &[Column::GuildId]).await?;
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(form.forms()));
    }
    transaction.commit().await?;
    finish(engine, member, &written).await;
    Ok(())
}

/// Writes the settings of `row`, those of a button; `written` names them for the
/// journal.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    mut row: ActiveModel,
    written: &str,
) -> Result<(), Failure> {
    row.guild_id = Set(member.guild_id.clone());
    create_or_change(&engine.db, row, &[Column::GuildId]).await?;
    finish(engine, member, written).await;
    Ok(())
}

/// Tells the journal and the bot.
async fn finish(engine: &AEngine, member: &InGuild, written: &str) {
    let details = format!("Champs : {written}");
    note(
        &engine.db,
        member,
        "Réglages de l'automod des tags",
        &details,
    )
    .await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_changed(&member.guild_id);
}

/// The settings of a server that never saved any.
pub(super) fn usual_settings() -> Value {
    merged([
        json!({
            "enabled": false,
            "testMode": false,
            "onJoin": true,
            "onTagChange": true,
            "exemptRoleIds": [],
            "exemptUserIds": [],
            "alertChannelId": null,
            "allowlistOnly": false,
            "allowlistAction": MILDEST_ACTION,
            "allowlistDurationMin": null,
            "sharedListEnabled": false,
            "sharedListAction": MILDEST_ACTION,
            "sharedListDurationMin": null,
            "presetCategories": [],
            "presetAction": MILDEST_ACTION,
            "presetDurationMin": null,
            "presetExcluded": [],
        }),
        json!({
            "waveEnabled": false,
            "waveMode": "ADAPTIVE",
            "wavePreset": "NORMAL",
            "waveThreshold": 5,
            "waveWindowSec": 120,
            "waveAction": "JAIL",
            "waveDurationMin": null,
            "waveBlockHours": 24,
            "waveReportFleet": true,
            "newAccountEnabled": false,
            "newAccountDays": 7,
            "newAccountScope": "UNKNOWN",
            "newAccountAction": MILDEST_ACTION,
            "newAccountDurationMin": null,
            "massAdoptEnabled": false,
            "massAdoptThreshold": 5,
            "massAdoptWindowMin": 60,
            "massAdoptAction": MILDEST_ACTION,
            "impersonationEnabled": false,
            "impersonationAction": MILDEST_ACTION,
            "impersonationDurationMin": null,
        }),
    ])
}

pub(super) fn settings_as_json(config: Model) -> Value {
    merged([
        json!({
            "guildId": config.guild_id,
            "enabled": config.enabled,
            "testMode": config.test_mode,
            "onJoin": config.on_join,
            "onTagChange": config.on_tag_change,
            "exemptRoleIds": config.exempt_role_ids.unwrap_or_default(),
            "exemptUserIds": config.exempt_user_ids.unwrap_or_default(),
            "alertChannelId": config.alert_channel_id,
            "updatedAt": iso_date(&config.updated_at),
        }),
        json!({
            "allowlistOnly": config.allowlist_only,
            "allowlistAction": config.allowlist_action,
            "allowlistDurationMin": config.allowlist_duration_min,
            "sharedListEnabled": config.shared_list_enabled,
            "sharedListAction": config.shared_list_action,
            "sharedListDurationMin": config.shared_list_duration_min,
            "presetCategories": config.preset_categories.unwrap_or_default(),
            "presetAction": config.preset_action,
            "presetDurationMin": config.preset_duration_min,
            "presetExcluded": config.preset_excluded.unwrap_or_default(),
        }),
        json!({
            "waveEnabled": config.wave_enabled,
            "waveMode": config.wave_mode,
            "wavePreset": config.wave_preset,
            "waveThreshold": config.wave_threshold,
            "waveWindowSec": config.wave_window_sec,
            "waveAction": config.wave_action,
            "waveDurationMin": config.wave_duration_min,
            "waveBlockHours": config.wave_block_hours,
            "waveReportFleet": config.wave_report_fleet,
        }),
        json!({
            "newAccountEnabled": config.new_account_enabled,
            "newAccountDays": config.new_account_days,
            "newAccountScope": config.new_account_scope,
            "newAccountAction": config.new_account_action,
            "newAccountDurationMin": config.new_account_duration_min,
            "massAdoptEnabled": config.mass_adopt_enabled,
            "massAdoptThreshold": config.mass_adopt_threshold,
            "massAdoptWindowMin": config.mass_adopt_window_min,
            "massAdoptAction": config.mass_adopt_action,
            "impersonationEnabled": config.impersonation_enabled,
            "impersonationAction": config.impersonation_action,
            "impersonationDurationMin": config.impersonation_duration_min,
        }),
    ])
}
