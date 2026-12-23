//! `GET /raid-protection`: how the server defends itself against raids, and
//! what waits for the staff: reports, invitations, known scam images.
//!
//! The settings are the server's own, even inside a network. Changing them
//! stays with the bot: it applies them on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{Doing, enter};
use crate::{
    common::{
        db::now,
        format::{iso_date, merged},
        response::Failure,
    },
    entities::{
        invite_approval_request as invite_request, member_report as report,
        raid_protection_config as settings, scam_image_hash as scam_image,
    },
    guild::{access::Own, network::data_server},
};
use sea_orm::Condition;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let (settings, report_stats, pending_invites, scam_images) = tokio::try_join!(
        of_server(db, guild_id),
        report_stats(db, &data_id),
        invite_request::Entity::find()
            .filter(invite_request::Column::GuildId.eq(guild_id))
            .filter(invite_request::Column::Status.eq("PENDING"))
            .count(db),
        scam_image::Entity::find()
            .filter(
                Condition::any()
                    .add(scam_image::Column::GuildId.eq(data_id.as_str()))
                    .add(scam_image::Column::GuildId.is_null()),
            )
            .count(db),
    )?;
    let answer = json!({
        "config": shown(&settings),
        "reportStats": report_stats,
        "pendingInvites": pending_invites,
        "scamImageCount": scam_images,
    });
    Ok(Json(answer).into_response())
}

/// The settings of the server, written with every switch off the first time
/// the page opens: nothing changes in what the bot does.
async fn of_server(db: &ADb, guild_id: &str) -> Result<settings::Model, DbErr> {
    if let Some(saved) = settings::Entity::find_by_id(guild_id).one(db).await? {
        return Ok(saved);
    }
    let first = settings::ActiveModel {
        guild_id: Set(guild_id.to_owned()),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    settings::Entity::insert_many([first])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    settings::Entity::find_by_id(guild_id)
        .one(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("raid_protection_configs {guild_id}")))
}

/// How many reports wait, were handled or were dismissed.
async fn report_stats(db: &ADb, data_id: &str) -> Result<Value, DbErr> {
    let counts: Vec<(String, i64)> = report::Entity::find()
        .select_only()
        .column(report::Column::Status)
        .column_as(report::Column::Id.count(), "count")
        .filter(report::Column::GuildId.eq(data_id))
        .group_by(report::Column::Status)
        .into_tuple()
        .all(db)
        .await?;
    let of = |status: &str| {
        counts
            .iter()
            .find(|(counted, _)| counted == status)
            .map_or(0, |(_, count)| *count)
    };
    Ok(json!({
        "pending": of("PENDING"),
        "resolved": of("RESOLVED"),
        "dismissed": of("DISMISSED"),
    }))
}

fn shown(settings: &settings::Model) -> Value {
    merged([
        json!({
            "guildId": settings.guild_id,
            "captchaEnabled": settings.captcha_enabled,
            "captchaChannelId": settings.captcha_channel_id,
            "captchaUnverifiedRoleId": settings.captcha_unverified_role_id,
            "captchaVerifiedRoleId": settings.captcha_verified_role_id,
            "captchaTimeoutMinutes": settings.captcha_timeout_minutes,
            "captchaMaxAttempts": settings.captcha_max_attempts,
            "captchaFailAction": settings.captcha_fail_action,
            "captchaLogChannelId": settings.captcha_log_channel_id,
            "captchaMode": settings.captcha_mode,
            "captchaVoiceChannelId": settings.captcha_voice_channel_id,
            "captchaVoiceLocale": settings.captcha_voice_locale,
            "captchaVoiceQueueLimit": settings.captcha_voice_queue_limit,
            "captchaTrigger": settings.captcha_trigger,
            "captchaUseServerIcon": settings.captcha_use_server_icon,
            "shieldLevel": settings.shield_level,
            "shieldPanelChannelId": settings.shield_panel_channel_id,
            "shieldPanelMessageId": settings.shield_panel_message_id,
            "shieldStatusChannelId": settings.shield_status_channel_id,
            "shieldState": settings.shield_state,
            "shieldChangedAt": settings.shield_changed_at.as_ref().map(iso_date),
            "shieldChangedBy": settings.shield_changed_by,
            "antiRaidEnabled": settings.anti_raid_enabled,
            "antiRaidJoinThreshold": settings.anti_raid_join_threshold,
            "antiRaidJoinWindowSec": settings.anti_raid_join_window_sec,
        }),
        json!({
            "antiRaidAction": settings.anti_raid_action,
            "antiRaidAlertChannelId": settings.anti_raid_alert_channel_id,
            "antiRaidAutoDisableMinutes": settings.anti_raid_auto_disable_minutes,
            "raidModeActive": settings.raid_mode_active,
            "raidModeActivatedAt": settings.raid_mode_activated_at.as_ref().map(iso_date),
            "raidModeManual": settings.raid_mode_manual,
            "accountAgeGuardEnabled": settings.account_age_guard_enabled,
            "accountAgeMinValue": settings.account_age_min_value,
            "accountAgeMinUnit": settings.account_age_min_unit,
            "accountAgeAction": settings.account_age_action,
            "accountAgeAlertChannelId": settings.account_age_alert_channel_id,
            "accountAgeMessage": settings.account_age_message,
            "accountAgeWhitelist": settings.account_age_whitelist.as_deref().unwrap_or_default(),
            "joinLockEnabled": settings.join_lock_enabled,
            "joinLockUntil": settings.join_lock_until.as_ref().map(iso_date),
            "joinLockKick": settings.join_lock_kick,
            "joinLockMessage": settings.join_lock_message,
            "dmLockEnabled": settings.dm_lock_enabled,
            "dmLockUntil": settings.dm_lock_until.as_ref().map(iso_date),
            "reportsEnabled": settings.reports_enabled,
            "reportsChannelId": settings.reports_channel_id,
            "reportsCooldownSec": settings.reports_cooldown_sec,
            "reportsAnonymous": settings.reports_anonymous,
            "tagRoleEnabled": settings.tag_role_enabled,
            "tagRoleId": settings.tag_role_id,
        }),
        json!({
            "scamFilterEnabled": settings.scam_filter_enabled,
            "scamFilterAction": settings.scam_filter_action,
            "scamFilterTimeoutMin": settings.scam_filter_timeout_min,
            "scamFilterCustomDomains": settings.scam_filter_custom_domains.as_deref().unwrap_or_default(),
            "scamFilterWhitelist": settings.scam_filter_whitelist.as_deref().unwrap_or_default(),
            "scamFilterAlertChannelId": settings.scam_filter_alert_channel_id,
            "scamImageFilterEnabled": settings.scam_image_filter_enabled,
            "scamQrFilterEnabled": settings.scam_qr_filter_enabled,
            "scamQrTrustedMessages": settings.scam_qr_trusted_messages,
            "scamOcrEnabled": settings.scam_ocr_enabled,
            "inviteGuardEnabled": settings.invite_guard_enabled,
            "inviteEmergencyEnabled": settings.invite_emergency_enabled,
            "inviteRequireUnitary": settings.invite_require_unitary,
            "inviteValidationEnabled": settings.invite_validation_enabled,
            "inviteSpamThreshold": settings.invite_spam_threshold,
            "inviteSpamWindowSec": settings.invite_spam_window_sec,
            "inviteAlertChannelId": settings.invite_alert_channel_id,
            "inviteBypassRoleIds": settings.invite_bypass_role_ids.as_deref().unwrap_or_default(),
            "rolePersistEnabled": settings.role_persist_enabled,
            "rolePersistMode": settings.role_persist_mode,
            "rolePersistRoleIds": settings.role_persist_role_ids.as_deref().unwrap_or_default(),
            "rolePersistMaxDays": settings.role_persist_max_days,
            "rolePersistStaff": settings.role_persist_staff,
            "otherInvitesMode": settings.other_invites_mode,
            "otherFriendInvites": settings.other_friend_invites,
        }),
        json!({
            "otherForwardsMode": settings.other_forwards_mode,
            "otherTagsMode": settings.other_tags_mode,
            "otherServers": settings.other_servers.as_deref().unwrap_or_default(),
            "otherSanction": settings.other_sanction,
            "otherDurationMin": settings.other_duration_min,
            "fileFilterMode": settings.file_filter_mode,
            "fileGroups": settings.file_groups.as_deref().unwrap_or_default(),
            "fileExtensions": settings.file_extensions.as_deref().unwrap_or_default(),
            "fileRejectCorrupted": settings.file_reject_corrupted,
            "fileSanction": settings.file_sanction,
            "fileDurationMin": settings.file_duration_min,
            "jailRoleId": settings.jail_role_id,
            "jailChannelId": settings.jail_channel_id,
            "jailStripRoles": settings.jail_strip_roles,
            "discordQuarantineSyncEnabled": settings.discord_quarantine_sync_enabled,
            "visionEnabled": settings.vision_enabled,
            "visionSanction": settings.vision_sanction,
            "visionDurationMin": settings.vision_duration_min,
            "visionReviewChannelId": settings.vision_review_channel_id,
            "visionNotifyMember": settings.vision_notify_member,
            "visionUncertainDelete": settings.vision_uncertain_delete,
            "createdAt": iso_date(&settings.created_at),
            "updatedAt": iso_date(&settings.updated_at),
        }),
    ])
}
