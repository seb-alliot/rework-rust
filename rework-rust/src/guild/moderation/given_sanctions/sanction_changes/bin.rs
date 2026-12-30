//! The deleted sanctions, kept a while and brought back.
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::archive_and_removal::note;
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::{format::iso_date, sent_values::date};
use entities_sanctions::{
    sanction::{self, SanctionStatus, SanctionType},
    sanction_deletion as deletion, sanction_evidence_file as evidence, sanction_report as report,
    sanction_table,
};
use guild_core::{access::InGuild, network::data_server_of};

/// The row of a sanction, as the bot keeps it in the bin.
pub(super) fn snapshot(row: &sanction::Model) -> Value {
    let date = |date: &Option<NaiveDateTime>| date.as_ref().map(iso_date);
    json!({
        "id": row.id,
        "guildId": row.guild_id,
        "originGuildId": row.origin_guild_id,
        "type": row.kind.db_value(),
        "status": row.status.db_value(),
        "targetUserId": row.target_user_id,
        "targetTag": row.target_tag,
        "moderatorUserId": row.moderator_user_id,
        "moderatorTag": row.moderator_tag,
        "reason": row.reason,
        "durationSeconds": row.duration_seconds,
        "expiresAt": date(&row.expires_at),
        "nextActionAt": date(&row.next_action_at),
        "weight": row.weight,
        "resolvedAt": date(&row.resolved_at),
        "resolutionNote": row.resolution_note,
        "lastReportReminderAt": date(&row.last_report_reminder_at),
        "managerReportEscalatedAt": date(&row.manager_report_escalated_at),
        "appealable": row.appealable,
        "appealLockedAt": date(&row.appeal_locked_at),
        "appealLockedByUserId": row.appeal_locked_by_user_id,
        "appealLockReason": row.appeal_lock_reason,
        "archivedAt": date(&row.archived_at),
        "archivedByUserId": row.archived_by_user_id,
        "archiveReason": row.archive_reason,
        "sanctionTableId": row.sanction_table_id,
        "groupId": row.group_id,
        "createdAt": iso_date(&row.created_at),
        "updatedAt": iso_date(&row.updated_at),
    })
}

/// The row a snapshot was taken from; `None` when it lacks what every sanction
/// has.
fn row_in(snapshot: &Value) -> Option<sanction::ActiveModel> {
    let text = |name: &str| snapshot[name].as_str().map(str::to_string);
    let when = |name: &str| date(&snapshot[name]);
    let whole = |name: &str| {
        let whole = snapshot[name].as_i64();
        whole.and_then(|whole| i32::try_from(whole).ok())
    };
    Some(sanction::ActiveModel {
        id: Set(text("id")?),
        guild_id: Set(text("guildId")?),
        origin_guild_id: Set(text("originGuildId")),
        kind: Set(snapshot["type"].as_str()?.parse::<SanctionType>().ok()?),
        status: Set(snapshot["status"]
            .as_str()?
            .parse::<SanctionStatus>()
            .ok()?),
        target_user_id: Set(text("targetUserId")?),
        target_tag: Set(text("targetTag")),
        moderator_user_id: Set(text("moderatorUserId")?),
        moderator_tag: Set(text("moderatorTag")),
        reason: Set(text("reason")?),
        duration_seconds: Set(whole("durationSeconds")),
        expires_at: Set(when("expiresAt")),
        next_action_at: Set(when("nextActionAt")),
        weight: Set(whole("weight").unwrap_or(1)),
        resolved_at: Set(when("resolvedAt")),
        resolution_note: Set(text("resolutionNote")),
        last_report_reminder_at: Set(when("lastReportReminderAt")),
        manager_report_escalated_at: Set(when("managerReportEscalatedAt")),
        appealable: Set(snapshot["appealable"].as_bool().unwrap_or(true)),
        appeal_locked_at: Set(when("appealLockedAt")),
        appeal_locked_by_user_id: Set(text("appealLockedByUserId")),
        appeal_lock_reason: Set(text("appealLockReason")),
        archived_at: Set(when("archivedAt")),
        archived_by_user_id: Set(text("archivedByUserId")),
        archive_reason: Set(text("archiveReason")),
        sanction_table_id: Set(text("sanctionTableId")),
        group_id: Set(text("groupId")),
        created_at: Set(when("createdAt")?),
        updated_at: Set(when("updatedAt").unwrap_or_else(now)),
    })
}

/// Brings back the sanction of the deletion `id`, under its own identifier, with
/// its reports and its evidence; gives that identifier. Whoever calls it has gone
/// through [`super::check_removal`].
pub async fn restore(engine: &AEngine, member: &InGuild, id: &str) -> Result<String, Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, &member.guild_id, sanction::Entity).await;
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let transaction = db.begin().await?;
    // Held until it is marked: asked twice at once, it is only restored once.
    let deletion = search!(deletion::Entity => Id eq id, GuildId eq data_id.as_str())
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.sanction_deletion_not_found"))?;
    if deletion.restored_at.is_some() {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.sanction_already_restored",
        ));
    }
    let sanction_id = deletion.sanction_id.as_str();
    let scale = deletion.snapshot["sanctionTableId"].as_str();
    let has_lost_scale = match scale {
        Some(table_id) => {
            let known = sanction_table::Entity::find_by_id(table_id);
            known.count(&transaction).await? == 0
        }
        None => false,
    };
    let taken = sanction::Entity::find_by_id(sanction_id)
        .count(&transaction)
        .await?;
    if taken > 0 {
        return Err(refused(StatusCode::CONFLICT, "api.sanction_id_taken"));
    }
    let Some(mut row) = row_in(&deletion.snapshot) else {
        tracing::error!(deletion = id, "instantané de sanction illisible");
        return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "api.internal"));
    };
    if has_lost_scale {
        row.sanction_table_id = Set(None);
    }

    sanction::Entity::insert(row)
        .exec_without_returning(&transaction)
        .await?;
    let reports = deletion.report_ids.as_deref().unwrap_or_default();
    report::Entity::update_many()
        .set(report::ActiveModel {
            sanction_id: Set(Some(sanction_id.to_string())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(report::Column::GuildId.eq(data_id.as_str()))
        .filter(report::Column::Id.is_in(reports.iter().map(String::as_str)))
        .filter(report::Column::SanctionId.is_null())
        .exec(&transaction)
        .await?;
    let files = deletion.evidence_file_ids.as_deref().unwrap_or_default();
    evidence::Entity::update_many()
        .set(evidence::ActiveModel {
            sanction_id: Set(Some(sanction_id.to_string())),
            ..Default::default()
        })
        .filter(evidence::Column::GuildId.eq(data_id.as_str()))
        .filter(evidence::Column::Id.is_in(files.iter().map(String::as_str)))
        .filter(evidence::Column::SanctionId.is_null())
        .exec(&transaction)
        .await?;
    deletion::Entity::update_many()
        .set(deletion::ActiveModel {
            restored_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(deletion::Column::Id.eq(id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let details = format!("Infraction {sanction_id} restaurée depuis les suppressions.");
    note(db, member, "Restauration infraction", &details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(deletion.sanction_id)
}
