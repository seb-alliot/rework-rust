//! Changes the report of a sanction already written.
use std::collections::BTreeSet;

use runique::sea_orm::{Condition, DerivePartialModel, TransactionTrait};
use runique::{prelude::*, translation::t};

use super::evidence_files::moderating;
use crate::applied_sanctions::duration_label;
use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_sanctions::{
    linked_account as link,
    linked_account::LinkedAccountStatus,
    sanction::{self, SanctionType},
    sanction_report::{ActiveModel, Column, Entity, Model},
};
use guild_core::{
    access::InGuild,
    journal,
    network::{data_server, data_server_of},
};

/// What is added to the reason of a sanction copied on a linked account, lately and
/// before.
const COPIED: [&str; 2] = ["[Comptes liés] ", "[Synchronisation DC] "];
/// A sanction and its copies are given this close to each other.
const COPIED_WITHIN: runique::chrono::Duration = runique::chrono::Duration::seconds(60);

/// What the reports take from a sanction, and what tells its copies.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "sanction::Entity")]
struct Given {
    id: String,
    kind: SanctionType,
    target_user_id: String,
    target_tag: Option<String>,
    moderator_user_id: String,
    moderator_tag: Option<String>,
    reason: String,
    duration_seconds: Option<i32>,
    group_id: Option<String>,
    created_at: NaiveDateTime,
}

/// What a report holds that can be changed.
pub struct Changes {
    /// The articles, as JSON.
    pub broken_rules: String,
    pub detailed_reason: String,
    pub evidence_links: Vec<String>,
    pub additional_notes: Option<String>,
}

/// Refuses those who may not write reports.
pub async fn check(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    moderating(db, member).await
}

/// Writes `changes` on the report `id`, and on those of the same sanction given to
/// the linked accounts. Whoever calls it has gone through [`check`].
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    changes: Changes,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let report = search!(Entity => Id eq id, GuildId eq data_id.as_str())
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.sanction_report_not_found"))?;
    let session = &member.session;
    if report.created_by_user_id != session.user_id && !member.access.can_manage_settings() {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.sanction_report_author_only",
        ));
    }
    if changes.broken_rules.is_empty() || changes.detailed_reason.is_empty() {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.sanction_report_incomplete",
        ));
    }
    if changes.evidence_links.is_empty() {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.sanction_report_without_proof",
        ));
    }

    let mut changed = ActiveModel::from(report);
    set_changed_columns(&mut changed, changes);
    let report = changed.update(db).await?;
    if let Err(error) = copy_to_linked_accounts(db, &member.guild_id, &report).await {
        tracing::error!(%error, report = id, "rapport non recopié sur les comptes liés");
    }

    let details = format!("Rapport {id} modifié par {}.", session.username);
    let entry = journal::Entry {
        module: "Sanctions",
        action: "Modification rapport sanction",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

fn set_changed_columns(report: &mut ActiveModel, changes: Changes) {
    report.broken_rules = Set(changes.broken_rules);
    report.detailed_reason = Set(changes.detailed_reason);
    report.evidence_links = Set(Some(changes.evidence_links));
    report.additional_notes = Set(changes.additional_notes);
    report.updated_at = Set(now());
}

/// The same sanction, given to the linked accounts at the same time, has the same
/// report: all of them are written, or none.
pub(super) async fn copy_to_linked_accounts(
    db: &ADb,
    guild_id: &str,
    report: &Model,
) -> Result<(), DbErr> {
    let Some(sanction_id) = report.sanction_id.as_deref() else {
        return Ok(());
    };
    let data_id = data_server_of(db, guild_id, Entity).await;
    let links_data_id = data_server(db, guild_id).await;
    let data_ids = (data_id.as_str(), links_data_id.as_str());
    let transaction = db.begin().await?;
    let sanction: Option<Given> = sanction::Entity::find_by_id(sanction_id)
        .into_partial_model()
        .one(&transaction)
        .await?;
    let Some(sanction) = sanction else {
        return Ok(());
    };
    let copies = copies_of(&transaction, data_ids, &sanction).await?;
    if copies.is_empty() {
        return Ok(());
    }
    let changes = || Changes {
        broken_rules: report.broken_rules.clone(),
        detailed_reason: report.detailed_reason.clone(),
        evidence_links: report.evidence_links.clone().unwrap_or_default(),
        additional_notes: report.additional_notes.clone(),
    };
    let found: Vec<(Option<String>, String)> = Entity::find()
        .select_only()
        .columns([Column::SanctionId, Column::Id])
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::SanctionId.is_in(copies.iter().map(|copy| copy.id.as_str())))
        .into_tuple()
        .all(&transaction)
        .await?;
    // One report for each copy, even when it has several.
    let mut written: HashMap<String, String> = HashMap::new();
    for (sanction_id, id) in found {
        if let Some(sanction_id) = sanction_id {
            written.entry(sanction_id).or_insert(id);
        }
    }
    if !written.is_empty() {
        let mut changed = <ActiveModel as Default>::default();
        set_changed_columns(&mut changed, changes());
        Entity::update_many()
            .set(changed)
            .filter(Column::Id.is_in(written.values().map(String::as_str)))
            .exec(&transaction)
            .await?;
    }
    let without_report = copies
        .into_iter()
        .filter(|copy| !written.contains_key(&copy.id));
    let added = without_report.map(|copy| {
        let named = |tag: Option<String>| {
            let tag = tag.map(|tag| tag.trim().to_string());
            tag.filter(|tag| !tag.is_empty())
        };
        let mut added = ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            created_at: Set(now()),
            guild_id: Set(data_id.to_string()),
            sanction_id: Set(Some(copy.id)),
            staff_pseudo: Set(
                named(copy.moderator_tag).unwrap_or_else(|| report.staff_pseudo.clone())
            ),
            incident_at: Set(report.incident_at),
            member_pseudo: Set(named(copy.target_tag)
                .unwrap_or_else(|| format!("Utilisateur {}", copy.target_user_id))),
            member_reference: Set(copy.target_user_id),
            // It is the same sanction.
            sanction_type: Set(report.sanction_type.clone()),
            sanction_duration_label: Set(copy.duration_seconds.and_then(duration_label)),
            created_by_user_id: Set(report.created_by_user_id.clone()),
            created_by_tag: Set(report.created_by_tag.clone()),
            ..Default::default()
        };
        set_changed_columns(&mut added, changes());
        added
    });
    let added: Vec<ActiveModel> = added.collect();
    if !added.is_empty() {
        Entity::insert_many(added)
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await
}

/// The copies of `sanction` on the accounts linked to the sanctioned one.
async fn copies_of<C: ConnectionTrait>(
    db: &C,
    (data_id, links_data_id): (&str, &str),
    sanction: &Given,
) -> Result<Vec<Given>, DbErr> {
    // Given together, they carry the same group; those from before are told by what they
    // have in common.
    if let Some(group_id) = sanction.group_id.as_deref() {
        return search!(sanction::Entity =>
            GuildId eq data_id, GroupId eq group_id, Id ne sanction.id.as_str())
        .into_select()
        .into_partial_model()
        .all(db)
        .await;
    }
    let others = linked_to(db, links_data_id, &sanction.target_user_id).await?;
    if others.is_empty() {
        return Ok(Vec::new());
    }
    let (after, before) = (
        sanction.created_at - COPIED_WITHIN,
        sanction.created_at + COPIED_WITHIN,
    );
    let mut copies: Vec<Given> = search!(sanction::Entity =>
        GuildId eq data_id, TargetUserId in (others), Kind eq sanction.kind.clone(),
        ModeratorUserId eq sanction.moderator_user_id.as_str(),
        CreatedAt range (after, before))
    .into_select()
    .into_partial_model()
    .all(db)
    .await?;
    let bare = |reason: &str| {
        let bare = COPIED.iter().fold(reason.to_string(), |reason, copied| {
            reason.replacen(copied, "", 1)
        });
        bare.trim().to_string()
    };
    let reason = bare(&sanction.reason);
    copies.retain(|copy| {
        let other = bare(&copy.reason);
        other.contains(&reason) || reason.contains(&other)
    });
    Ok(copies)
}

/// The accounts linked to `user_id`, whatever the number of links between them.
async fn linked_to<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_id: &str,
) -> Result<Vec<String>, DbErr> {
    let mut known = BTreeSet::from([user_id.to_string()]);
    let mut last = vec![user_id.to_string()];
    while !last.is_empty() {
        let of_last = Condition::any()
            .add(link::Column::User1Id.is_in(last.clone()))
            .add(link::Column::User2Id.is_in(last));
        let links: Vec<(String, String)> = link::Entity::find()
            .select_only()
            .columns([link::Column::User1Id, link::Column::User2Id])
            .filter(link::Column::GuildId.eq(data_id))
            .filter(link::Column::Status.eq(LinkedAccountStatus::Validated))
            .filter(of_last)
            .into_tuple()
            .all(db)
            .await?;
        let found = links.into_iter().flat_map(|(one, other)| [one, other]);
        last = found.filter(|id| known.insert(id.clone())).collect();
    }
    known.remove(user_id);
    Ok(known.into_iter().collect())
}
