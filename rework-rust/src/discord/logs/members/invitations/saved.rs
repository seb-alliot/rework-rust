//! The invitations of a server, as the dashboard shows them (`inviteService.ts`).
use runique::{prelude::*, sea_orm::TransactionTrait};
use sea_query::OnConflict;

use super::invite::Invite;
use base_database::db::now;
use base_discord::server_content::server;
use entities_measures::guild_invite::{ActiveModel, Column, Entity, Model};
use guild_discord_logs::publishing::cut;

const LONGEST_SOURCE: usize = 60;
/// What Discord may change of one already kept.
const CHANGING: [Column; 7] = [
    Column::Uses,
    Column::MaxUses,
    Column::ExpiresAt,
    Column::InviterId,
    Column::InviterTag,
    Column::IsTemporary,
    Column::IsDeleted,
];

/// Writes those that are new and those that changed.
pub async fn write_all(db: &ADb, guild_id: &str, invites: &[Invite]) -> Result<(), DbErr> {
    if invites.is_empty() {
        return Ok(());
    }
    let own_id = own_id().await;
    let codes: Vec<&str> = invites.iter().map(|invite| invite.code.as_str()).collect();
    let rows = search!(Entity => Code in (codes)).all(db).await?;
    let kept: HashMap<&str, &Model> = rows.iter().map(|row| (row.code.as_str(), row)).collect();

    let mut new = Vec::new();
    let mut changed = Vec::new();
    for invite in invites {
        let row = row(guild_id, invite, own_id.as_deref());
        match kept.get(invite.code.as_str()) {
            None => new.push(row),
            Some(kept) => changed.extend(change_of(kept, invite, own_id.as_deref())),
        }
    }
    let transaction = db.begin().await?;
    if !new.is_empty() {
        Entity::insert_many(new)
            .on_conflict(OnConflict::column(Column::Code).do_nothing().to_owned())
            .exec_without_returning(&transaction)
            .await?;
    }
    for change in changed {
        change.update(&transaction).await?;
    }
    transaction.commit().await
}

/// An invitation just made.
pub async fn write_one(db: &ADb, guild_id: &str, invite: &Invite) -> Result<(), DbErr> {
    let own_id = own_id().await;
    let changing = OnConflict::column(Column::Code)
        .update_columns(CHANGING)
        .update_column(Column::UpdatedAt)
        .to_owned();
    Entity::insert(row(guild_id, invite, own_id.as_deref()))
        .on_conflict(changing)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

pub async fn mark_deleted(db: &ADb, code: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::IsDeleted, Expr::value(true))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Code.eq(code))
        .exec(db)
        .await?;
    Ok(())
}

async fn own_id() -> Option<String> {
    server::bot_id().await.ok()
}

/// What Discord says of it.
fn told(invite: &Invite) -> ActiveModel {
    let inviter = invite.inviter.as_ref();
    ActiveModel {
        uses: Set(invite.uses),
        max_uses: Set(invite.max_uses),
        expires_at: Set(invite.expires_at),
        inviter_id: Set(inviter.map(|inviter| inviter.id.clone())),
        inviter_tag: Set(inviter.map(|inviter| inviter.tag.clone())),
        is_temporary: Set(invite.is_temporary),
        is_deleted: Set(false),
        ..Default::default()
    }
}

fn row(guild_id: &str, invite: &Invite, own_id: Option<&str>) -> ActiveModel {
    ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.to_string()),
        code: Set(invite.code.clone()),
        source_label: Set(source_of(invite, own_id)),
        created_at: Set(invite.created_at.unwrap_or_else(now)),
        updated_at: Set(now()),
        ..told(invite)
    }
}

fn change_of(kept: &Model, invite: &Invite, own_id: Option<&str>) -> Option<ActiveModel> {
    let inviter = invite.inviter.as_ref();
    let is_same = kept.uses == invite.uses
        && kept.max_uses == invite.max_uses
        && kept.expires_at == invite.expires_at
        && kept.inviter_id.as_deref() == invite.inviter_id()
        && kept.inviter_tag.as_deref() == inviter.map(|inviter| inviter.tag.as_str())
        && kept.is_temporary == invite.is_temporary
        && !kept.is_deleted;
    let has_source = kept.source_label.as_ref().is_some_and(|it| !it.is_empty());
    // One written by hand is never replaced.
    let source = source_of(invite, own_id).filter(|_| !has_source);
    if is_same && source.is_none() {
        return None;
    }
    let mut change = ActiveModel {
        id: Set(kept.id.clone()),
        updated_at: Set(now()),
        ..told(invite)
    };
    if source.is_some() {
        change.source_label = Set(source);
    }
    Some(change)
}

/// Where the newcomers of an invitation made by another bot come from. Those of Kotbo are
/// named by what makes them.
fn source_of(invite: &Invite, own_id: Option<&str>) -> Option<String> {
    let inviter = invite.inviter.as_ref()?;
    if !inviter.is_bot || Some(inviter.id.as_str()) == own_id {
        return None;
    }
    let name: Vec<&str> = inviter.username.split_whitespace().collect();
    if name.is_empty() {
        return Some("Bot".to_string());
    }
    Some(cut(&format!("Bot-{}", name.join(" ")), LONGEST_SOURCE))
}
