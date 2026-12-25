//! `GET /wellbeing/config`: how the cell is made up and set, for those who
//! direct it. Changing it stays with the bot, which warns the cell.
//! `POST /wellbeing/access-review`: the owner confirms who is in it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{Cell, closed, listed, refused};
use base::common::{
    database::db::now,
    web::response::Failure,
    writing::format::{iso_date, merged},
};
use entities_support::wellbeing_config as config;
use guild_core::access::{InGuild, Own};

/// What warns the cell until the owner chooses.
const USUAL_ALERTS: [&str; 10] = [
    "BREAK_GLASS",
    "EMERGENCY_READ",
    "CONFIG_CHANGE",
    "REPORT",
    "REMINDER",
    "MEMBERSHIP_CHANGE",
    "PURGE_SOON",
    "UNUSUAL_ACCESS",
    "DISSOLUTION",
    "DISTRESS",
];

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter(&engine.db, member).await?;
    if !cell.is_director {
        return Err(closed("api.wellbeing_direction_only"));
    }
    let config = cell
        .config
        .as_ref()
        .map_or_else(|| never_set(cell.guild_id()), settings_as_json);
    Ok(Json(json!({ "config": config })).into_response())
}

/// `POST /wellbeing/access-review`: the reminder starts again from today.
pub async fn confirm_accesses(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter(db, member).await?;
    if !cell.is_owner {
        return Err(closed("api.wellbeing_owner_confirms"));
    }
    if cell.config.is_none() {
        return Err(refused(StatusCode::NOT_FOUND, "api.wellbeing_not_set_up"));
    }
    let reviewed_at = now();
    let changes = config::ActiveModel {
        guild_id: Set(cell.guild_id().to_owned()),
        access_reviewed_at: Set(Some(reviewed_at)),
        access_review_sent_at: Set(None),
        ..Default::default()
    };
    changes.update(db).await?;

    let action = "Revue des accès Cellule de suivi";
    let details = "Composition de la cellule et de la direction confirmée.";
    cell.noted(&engine, "Manuel", action, details).await;
    Ok(Json(json!({ "accessReviewedAt": iso_date(&reviewed_at) })).into_response())
}

/// Before the owner saves anything.
fn never_set(guild_id: &str) -> Value {
    json!({
        "guildId": guild_id,
        "enabled": false,
        "teamRoleIds": [],
        "teamUserIds": [],
        "directorRoleIds": [],
        "directorUserIds": [],
        "requireReason": true,
        "alertChannelId": null,
        "alertUserIds": [],
        "alertEvents": USUAL_ALERTS,
        "breakGlassApproval": false,
        "reportEnabled": false,
        "staleCriticalDays": 7,
        "crisisProtocol": true,
        "followUpDays": 30,
        "sanctionSignal": false,
        "distressWatch": false,
        "networkPool": false,
        "profileRetentionMonths": 12,
    })
}

/// Everything but the resources, which have their own address.
fn settings_as_json(config: &config::Model) -> Value {
    let date = |date: &Option<NaiveDateTime>| date.as_ref().map(iso_date);
    merged([
        json!({
            "guildId": config.guild_id,
            "enabled": config.enabled,
            "teamRoleIds": listed(&config.team_role_ids),
            "teamUserIds": listed(&config.team_user_ids),
            "directorRoleIds": listed(&config.director_role_ids),
            "directorUserIds": listed(&config.director_user_ids),
            "requireReason": config.require_reason,
            "alertChannelId": config.alert_channel_id,
            "alertUserIds": listed(&config.alert_user_ids),
            "alertEvents": listed(&config.alert_events),
            "breakGlassApproval": config.break_glass_approval,
            "reportEnabled": config.report_enabled,
            "staleCriticalDays": config.stale_critical_days,
            "accessReviewedAt": date(&config.access_reviewed_at),
            "accessReviewSentAt": date(&config.access_review_sent_at),
            "backupUserId": config.backup_user_id,
            "digestSentAt": date(&config.digest_sent_at),
            "dissolutionAt": date(&config.dissolution_at),
            "dissolutionById": config.dissolution_by_id,
            "dissolutionByName": config.dissolution_by_name,
            "dissolutionKind": config.dissolution_kind,
        }),
        json!({
            "crisisProtocol": config.crisis_protocol,
            "followUpDays": config.follow_up_days,
            "sanctionSignal": config.sanction_signal,
            "distressWatch": config.distress_watch,
            "networkPool": config.network_pool,
            "profileRetentionMonths": config.profile_retention_months,
            "boardColumns": config.board_columns,
            "caseCategories": config.case_categories,
            "crisisTasks": config.crisis_tasks,
            "taskPlans": config.task_plans,
            "caseTags": config.case_tags,
            "noteTemplates": config.note_templates,
            "createdAt": iso_date(&config.created_at),
            "updatedAt": iso_date(&config.updated_at),
        }),
    ])
}
