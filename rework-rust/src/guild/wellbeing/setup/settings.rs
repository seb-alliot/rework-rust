//! `GET /wellbeing/config`: how the cell is made up and set, for those who
//! direct it. The writes are in `cell_settings`.
//! `POST /wellbeing/access-review`: the owner confirms who is in it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{Cell, closed, refused};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::{IsoDate, iso_date};
use entities_support::wellbeing_config as config;
use guild_core::access::{InGuild, Own};

/// What warns the cell until the owner chooses.
pub(super) const USUAL_ALERTS: [&str; 10] = [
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
    let Some(config) = &cell.config else {
        let config = never_set(cell.guild_id());
        return Ok(Json(json!({ "config": config })).into_response());
    };
    Ok(config_answer(config))
}

pub(super) fn config_answer(config: &config::Model) -> Response {
    let config = config.into();
    Json(ConfigAnswer { config }).into_response()
}

#[derive(Serialize)]
struct ConfigAnswer<'a> {
    config: CellSettings<'a>,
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
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CellSettings<'a> {
    guild_id: &'a str,
    enabled: bool,
    team_role_ids: &'a [String],
    team_user_ids: &'a [String],
    director_role_ids: &'a [String],
    director_user_ids: &'a [String],
    require_reason: bool,
    alert_channel_id: Option<&'a str>,
    alert_user_ids: &'a [String],
    alert_events: &'a [String],
    break_glass_approval: bool,
    report_enabled: bool,
    stale_critical_days: i32,
    access_reviewed_at: Option<IsoDate>,
    access_review_sent_at: Option<IsoDate>,
    backup_user_id: Option<&'a str>,
    digest_sent_at: Option<IsoDate>,
    dissolution_at: Option<IsoDate>,
    dissolution_by_id: Option<&'a str>,
    dissolution_by_name: Option<&'a str>,
    dissolution_kind: Option<&'a str>,
    crisis_protocol: bool,
    follow_up_days: i32,
    sanction_signal: bool,
    distress_watch: bool,
    network_pool: bool,
    profile_retention_months: i32,
    board_columns: &'a Value,
    case_categories: &'a Value,
    crisis_tasks: &'a Value,
    task_plans: &'a Value,
    case_tags: &'a Value,
    note_templates: &'a Value,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a config::Model> for CellSettings<'a> {
    fn from(config: &'a config::Model) -> Self {
        Self {
            guild_id: &config.guild_id,
            enabled: config.enabled,
            team_role_ids: config.team_role_ids.as_deref().unwrap_or_default(),
            team_user_ids: config.team_user_ids.as_deref().unwrap_or_default(),
            director_role_ids: config.director_role_ids.as_deref().unwrap_or_default(),
            director_user_ids: config.director_user_ids.as_deref().unwrap_or_default(),
            require_reason: config.require_reason,
            alert_channel_id: config.alert_channel_id.as_deref(),
            alert_user_ids: config.alert_user_ids.as_deref().unwrap_or_default(),
            alert_events: config.alert_events.as_deref().unwrap_or_default(),
            break_glass_approval: config.break_glass_approval,
            report_enabled: config.report_enabled,
            stale_critical_days: config.stale_critical_days,
            access_reviewed_at: config.access_reviewed_at.map(IsoDate),
            access_review_sent_at: config.access_review_sent_at.map(IsoDate),
            backup_user_id: config.backup_user_id.as_deref(),
            digest_sent_at: config.digest_sent_at.map(IsoDate),
            dissolution_at: config.dissolution_at.map(IsoDate),
            dissolution_by_id: config.dissolution_by_id.as_deref(),
            dissolution_by_name: config.dissolution_by_name.as_deref(),
            dissolution_kind: config.dissolution_kind.as_deref(),
            crisis_protocol: config.crisis_protocol,
            follow_up_days: config.follow_up_days,
            sanction_signal: config.sanction_signal,
            distress_watch: config.distress_watch,
            network_pool: config.network_pool,
            profile_retention_months: config.profile_retention_months,
            board_columns: &config.board_columns,
            case_categories: &config.case_categories,
            crisis_tasks: &config.crisis_tasks,
            task_plans: &config.task_plans,
            case_tags: &config.case_tags,
            note_templates: &config.note_templates,
            created_at: IsoDate(config.created_at),
            updated_at: IsoDate(config.updated_at),
        }
    }
}
