//! Archiving, closing to appeals and deleting several sanctions.
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t};

use super::{Change, bin::snapshot};
use crate::{
    MAX,
    applied_sanctions::{Person, linked_accounts::with_their_groups},
};
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_sanctions::{
    sanction, sanction_deletion as deletion, sanction_evidence_file as evidence,
    sanction_report as report,
};
use guild_core::{access::InGuild, journal, network::data_server_of};

/// Of why a sanction is archived, or closed to appeals.
const LONGEST_REASON: usize = 500;

/// Does `change` to the sanctions `ids`, to those given with them to linked accounts
/// too, and says how many it changed. Whoever calls it has gone through
/// [`super::check_change`].
pub async fn change_many(
    engine: &AEngine,
    member: &InGuild,
    change: Change,
    ids: &[&str],
    reason: Option<&str>,
) -> Result<u64, Failure> {
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    if ids.is_empty() {
        return Err(refused("api.sanctions_none_selected"));
    }
    if ids.len() as u64 > MAX {
        return Err(refused("api.sanctions_too_many_selected"));
    }
    let db = &engine.db;
    let data_id = data_server_of(db, &member.guild_id, sanction::Entity).await;
    let all = with_their_groups(db, &data_id, ids).await?;
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let by = Person::from(member);
    let changed = if change == Change::Delete {
        delete(db, &by, &data_id, &all).await?
    } else {
        change_sanctions(db, &by, &data_id, change, &all, reason).await?
    };
    let mut details = format!("{changed} infraction(s) sur {} sélectionnée(s).", ids.len());
    if let Some(reason) = reason.filter(|reason| !reason.is_empty()) {
        details.push_str(" Motif: ");
        details.push_str(reason);
    }
    note(db, member, change.action(), &details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(changed)
}

pub(super) async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Sanctions",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

/// `reason` is for an archive or a lock only.
pub(crate) async fn change_sanctions(
    db: &ADb,
    by: &Person,
    data_id: &str,
    change: Change,
    ids: &[&str],
    reason: Option<&str>,
) -> Result<u64, DbErr> {
    let by = by.id.clone();
    let reason = reason
        .map(|reason| cut_text(reason.trim(), LONGEST_REASON))
        .filter(|reason| !reason.is_empty())
        .map(str::to_string);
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
            changes.archive_reason = Set(reason);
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
            changes.appeal_lock_reason = Set(reason.filter(|_| is_locked));
        }
    }
    Ok(changed.set(changes).exec(db).await?.rows_affected)
}

/// Deletes the sanctions `ids`, each kept in the bin with what was attached to it:
/// its reports and its evidence lose their link with it.
pub(crate) async fn delete(
    db: &ADb,
    by: &Person,
    data_id: &str,
    ids: &[&str],
) -> Result<u64, DbErr> {
    let transaction = db.begin().await?;
    let deleted = search!(sanction::Entity => GuildId eq data_id, Id in (ids))
        .into_select()
        .all(&transaction)
        .await?;
    if deleted.is_empty() {
        return Ok(0);
    }
    let ids = || ids.iter().copied();
    let reports: Vec<Attached> = report::Entity::find()
        .select_only()
        .columns([report::Column::Id, report::Column::SanctionId])
        .filter(report::Column::GuildId.eq(data_id))
        .filter(report::Column::SanctionId.is_in(ids()))
        .into_tuple()
        .all(&transaction)
        .await?;
    let files: Vec<Attached> = evidence::Entity::find()
        .select_only()
        .columns([evidence::Column::Id, evidence::Column::SanctionId])
        .filter(evidence::Column::GuildId.eq(data_id))
        .filter(evidence::Column::SanctionId.is_in(ids()))
        .into_tuple()
        .all(&transaction)
        .await?;
    let (mut reports, mut files) = (by_sanction(reports), by_sanction(files));

    let kept = deleted.iter().map(|sanction| deletion::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        sanction_id: Set(sanction.id.clone()),
        snapshot: Set(snapshot(sanction)),
        report_ids: Set(Some(reports.remove(&sanction.id).unwrap_or_default())),
        evidence_file_ids: Set(Some(files.remove(&sanction.id).unwrap_or_default())),
        deleted_by_user_id: Set(by.id.clone()),
        deleted_by_tag: Set(Some(by.tag.clone())),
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

/// What is attached to a sanction, and that sanction.
type Attached = (String, Option<String>);

fn by_sanction(attached: Vec<Attached>) -> HashMap<String, Vec<String>> {
    let mut of: HashMap<_, Vec<_>> = HashMap::new();
    for (id, sanction_id) in attached {
        if let Some(sanction_id) = sanction_id {
            of.entry(sanction_id).or_default().push(id);
        }
    }
    of
}
