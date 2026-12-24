//! What the sanctions page does to the sanctions already given: archived, no
//! longer contestable, or deleted. One deleted stays in the bin a while
//! (`deleted_sanctions`), from which it comes back with its reports and its
//! evidence. Nothing is undone on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::TransactionTrait;

use super::MAX;
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, format::iso_date, response::Failure, sent_values::date},
    entities::{
        sanction::{self, SanctionStatus, SanctionType},
        sanction_deletion as deletion, sanction_evidence_file as evidence,
        sanction_report as report, sanction_table,
    },
    guild::{
        access::InGuild,
        features::sections::{Sections, admins_only},
        journal,
        network::data_server,
    },
};

const SANCTIONS: &str = "sanctions";

/// What is done to the sanctions picked.
#[derive(Clone, Copy, PartialEq)]
pub enum Change {
    Archive,
    Unarchive,
    /// The member can't contest them anymore.
    Lock,
    Unlock,
    Delete,
}

impl Change {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "archive" => Self::Archive,
            "unarchive" => Self::Unarchive,
            "lock" => Self::Lock,
            "unlock" => Self::Unlock,
            "delete" => Self::Delete,
            _ => return None,
        })
    }

    /// As the journal files it.
    fn action(self) -> &'static str {
        match self {
            Self::Archive => "Archivage infractions",
            Self::Unarchive => "Désarchivage infractions",
            Self::Lock => "Verrouillage contestation",
            Self::Unlock => "Déverrouillage contestation",
            Self::Delete => "Suppression infractions",
        }
    }
}

/// Refuses those who may not do it: deleting is for the administrators, the rest
/// for who sets the section up and moderates.
pub async fn check_change(db: &ADb, member: &InGuild, change: Change) -> Result<(), Failure> {
    if change == Change::Delete {
        return check_removal(db, member).await;
    }
    check_moderation(db, member).await
}

/// Refuses those who may not add sanctions to the server, or change them.
pub async fn check_moderation(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, SANCTIONS).await?.rights(SANCTIONS);
    let access = member.access;
    if (access.can_manage_settings() || rights.can_configure) && access.can_moderate() {
        Ok(())
    } else {
        Err(admins_only())
    }
}

/// Refuses those who may neither delete a sanction nor bring one back.
pub async fn check_removal(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    Sections::of(db, member, SANCTIONS).await?;
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let why = t("api.sanctions_delete_admins_only");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

/// Does `change` to the sanctions `ids`, and says how many it changed. Whoever
/// calls it has gone through [`check_change`].
pub async fn change_many(
    engine: &AEngine,
    member: &InGuild,
    change: Change,
    ids: &[&str],
) -> Result<u64, Failure> {
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    if ids.is_empty() {
        return Err(refused("api.sanctions_none_selected"));
    }
    if ids.len() as u64 > MAX {
        return Err(refused("api.sanctions_too_many_selected"));
    }
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let changed = if change == Change::Delete {
        delete(db, member, &data_id, ids).await?
    } else {
        write(db, member, &data_id, change, ids).await?
    };
    note(
        db,
        member,
        change.action(),
        &format!("{changed} infraction(s) sur {} sélectionnée(s).", ids.len()),
    )
    .await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(changed)
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Sanctions",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

async fn write(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    change: Change,
    ids: &[&str],
) -> Result<u64, DbErr> {
    let by = member.session.user_id.clone();
    let mut changes = sanction::ActiveModel {
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut changed = sanction::Entity::update_many()
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::Id.is_in(ids.iter().copied()));
    match change {
        Change::Archive => {
            changes.archived_at = Set(Some(now()));
            changes.archived_by_user_id = Set(Some(by));
            changes.archive_reason = Set(None);
            // One already archived keeps its date and who archived it.
            changed = changed.filter(sanction::Column::ArchivedAt.is_null());
        }
        Change::Unarchive => {
            changes.archived_at = Set(None);
            changes.archived_by_user_id = Set(None);
            changes.archive_reason = Set(None);
            changed = changed.filter(sanction::Column::ArchivedAt.is_not_null());
        }
        _ => {
            let is_locked = change == Change::Lock;
            changes.appealable = Set(!is_locked);
            changes.appeal_locked_at = Set(is_locked.then(now));
            changes.appeal_locked_by_user_id = Set(is_locked.then_some(by));
            changes.appeal_lock_reason = Set(None);
        }
    }
    Ok(changed.set(changes).exec(db).await?.rows_affected)
}

/// Deletes the sanctions `ids`, each kept in the bin with what was attached to it:
/// its reports and its evidence lose their link with it.
async fn delete(db: &ADb, member: &InGuild, data_id: &str, ids: &[&str]) -> Result<u64, DbErr> {
    let ids = || ids.iter().copied();
    let transaction = db.begin().await?;
    let deleted = sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::Id.is_in(ids()))
        .all(&transaction)
        .await?;
    if deleted.is_empty() {
        return Ok(0);
    }
    let reports: Vec<(String, Option<String>)> = report::Entity::find()
        .select_only()
        .columns([report::Column::Id, report::Column::SanctionId])
        .filter(report::Column::GuildId.eq(data_id))
        .filter(report::Column::SanctionId.is_in(ids()))
        .into_tuple()
        .all(&transaction)
        .await?;
    let files: Vec<(String, Option<String>)> = evidence::Entity::find()
        .select_only()
        .columns([evidence::Column::Id, evidence::Column::SanctionId])
        .filter(evidence::Column::GuildId.eq(data_id))
        .filter(evidence::Column::SanctionId.is_in(ids()))
        .into_tuple()
        .all(&transaction)
        .await?;
    let of = |attached: &[(String, Option<String>)], id: &str| -> Vec<String> {
        let of = attached.iter().filter(|(_, of)| of.as_deref() == Some(id));
        of.map(|(attached, _)| attached.clone()).collect()
    };

    let kept = deleted.iter().map(|sanction| deletion::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        sanction_id: Set(sanction.id.clone()),
        snapshot: Set(snapshot(sanction)),
        report_ids: Set(Some(of(&reports, &sanction.id))),
        evidence_file_ids: Set(Some(of(&files, &sanction.id))),
        deleted_by_user_id: Set(member.session.user_id.clone()),
        deleted_by_tag: Set(Some(member.session.username.clone())),
        deleted_at: Set(now()),
        restored_at: Set(None),
    });
    deletion::Entity::insert_many(kept)
        .exec_without_returning(&transaction)
        .await?;
    let gone = sanction::Entity::delete_many()
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::Id.is_in(ids()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(gone.rows_affected)
}

/// The row of a sanction, as the bot keeps it in the bin.
fn snapshot(row: &sanction::Model) -> Value {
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
        kind: Set(text("type")?.parse::<SanctionType>().ok()?),
        status: Set(text("status")?.parse::<SanctionStatus>().ok()?),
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

/// Deletes the sanction `id`. Whoever calls it has gone through
/// [`check_removal`].
pub async fn delete_one(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let found = sanction::Entity::find()
        .filter(sanction::Column::Id.eq(id))
        .filter(sanction::Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?;
    let Some(sanction) = found else {
        let why = t("api.sanction_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    delete(db, member, &data_id, &[id]).await?;
    let target = sanction.target_tag.as_ref();
    let details = format!(
        "Infraction {id} supprimée ({}) pour {}.",
        sanction.kind.db_value(),
        target.unwrap_or(&sanction.target_user_id),
    );
    note(db, member, "Suppression infraction", &details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

/// Brings back the sanction of the deletion `id`, under its own identifier, with
/// its reports and its evidence. Whoever calls it has gone through
/// [`check_removal`].
pub async fn restore(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let deletion = deletion::Entity::find()
        .filter(deletion::Column::Id.eq(id))
        .filter(deletion::Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.sanction_deletion_not_found"))?;
    if deletion.restored_at.is_some() {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.sanction_already_restored",
        ));
    }
    let sanction_id = deletion.sanction_id.as_str();
    let is_taken = sanction::Entity::find_by_id(sanction_id).count(db).await? > 0;
    if is_taken {
        return Err(refused(StatusCode::CONFLICT, "api.sanction_id_taken"));
    }
    let Some(mut row) = row_in(&deletion.snapshot) else {
        tracing::error!(deletion = id, "instantané de sanction illisible");
        return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "api.internal"));
    };
    // Its scale may be gone since.
    if let Some(table_id) = deletion.snapshot["sanctionTableId"].as_str()
        && sanction_table::Entity::find_by_id(table_id)
            .count(db)
            .await?
            == 0
    {
        row.sanction_table_id = Set(None);
    }

    let transaction = db.begin().await?;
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
    Ok(())
}
