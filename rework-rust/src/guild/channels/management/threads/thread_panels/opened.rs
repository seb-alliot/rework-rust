//! The threads the panels opened: who owns each one, whom they trust and whom they banned.
use runique::{prelude::*, sea_orm::TransactionTrait};

use base_database::db::now;
pub use entities_channels::panel_thread::Model as PanelThread;
use entities_channels::panel_thread::{ActiveModel, Column, Entity};

/// How many threads of a member are looked at for the limit of a button.
const MOST_LOOKED_AT: u64 = 100;

/// A thread just opened.
pub struct NewThread<'a> {
    pub thread_id: &'a str,
    pub guild_id: &'a str,
    pub panel_id: &'a str,
    pub button_id: &'a str,
    pub parent_id: &'a str,
    pub owner_id: &'a str,
}

/// `None` for a thread no panel opened.
pub async fn find(db: &ADb, thread_id: &str) -> Result<Option<PanelThread>, DbErr> {
    search!(Entity => ThreadId eq thread_id).first(db).await
}

pub async fn remember(db: &ADb, thread: &NewThread<'_>) -> Result<(), DbErr> {
    let row = ActiveModel {
        thread_id: Set(thread.thread_id.to_string()),
        guild_id: Set(thread.guild_id.to_string()),
        panel_id: Set(thread.panel_id.to_string()),
        button_id: Set(thread.button_id.to_string()),
        parent_id: Set(thread.parent_id.to_string()),
        owner_id: Set(thread.owner_id.to_string()),
        trusted_ids: Set(Some(Vec::new())),
        banned_ids: Set(Some(Vec::new())),
        created_at: Set(now()),
        ..Default::default()
    };
    Entity::insert(row).exec_without_returning(db).await?;
    Ok(())
}

pub async fn forget(db: &ADb, thread_id: &str) -> Result<(), DbErr> {
    Entity::delete_by_id(thread_id).exec(db).await?;
    Ok(())
}

/// How many threads the button opened.
pub async fn count(db: &ADb, panel_id: &str, button_id: &str) -> Result<u64, DbErr> {
    search!(Entity => PanelId eq panel_id, ButtonId eq button_id)
        .count(db)
        .await
}

/// A thread of a member, for what they may still open.
pub(super) struct Earlier {
    pub thread_id: String,
    pub closed_at: Option<NaiveDateTime>,
    pub created_at: NaiveDateTime,
}

/// The last threads the member opened with the button, the newest first.
pub(super) async fn earlier(
    db: &ADb,
    panel_id: &str,
    button_id: &str,
    member_id: &str,
) -> Result<Vec<Earlier>, DbErr> {
    let rows: Vec<(String, Option<NaiveDateTime>, NaiveDateTime)> = search!(
        Entity =>
        PanelId eq panel_id,
        ButtonId eq button_id,
        OwnerId eq member_id,
        desc CreatedAt
    )
    .into_select()
    .select_only()
    .columns([Column::ThreadId, Column::ClosedAt, Column::CreatedAt])
    .limit(MOST_LOOKED_AT)
    .into_tuple()
    .all(db)
    .await?;
    let rows = rows.into_iter();
    Ok(rows
        .map(|(thread_id, closed_at, created_at)| Earlier {
            thread_id,
            closed_at,
            created_at,
        })
        .collect())
}

/// Notes that these threads are closed, or open again.
pub async fn note_closed(db: &ADb, thread_ids: &[&str], is_closed: bool) -> Result<(), DbErr> {
    if thread_ids.is_empty() {
        return Ok(());
    }
    Entity::update_many()
        .col_expr(Column::ClosedAt, Expr::value(is_closed.then(now)))
        .filter(Column::ThreadId.is_in(thread_ids.iter().copied()))
        .exec(db)
        .await?;
    Ok(())
}

/// Keeps which message of the parent channel announces the thread.
pub async fn note_announced(db: &ADb, thread_id: &str, message_id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::AnnounceMessageId, Expr::value(message_id))
        .filter(Column::ThreadId.eq(thread_id))
        .exec(db)
        .await?;
    Ok(())
}

/// Changes whom the thread trusts, then whom it bans, from what the row says at this
/// instant: two changes at once both stay.
pub async fn change_lists(
    db: &ADb,
    thread_id: &str,
    change: impl FnOnce(&mut Vec<String>, &mut Vec<String>),
) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let row = search!(Entity => ThreadId eq thread_id)
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let row = row.ok_or(DbErr::RecordNotUpdated)?;
    let mut trusted = row.trusted_ids.unwrap_or_default();
    let mut banned = row.banned_ids.unwrap_or_default();
    change(&mut trusted, &mut banned);
    let changes = ActiveModel {
        thread_id: Set(row.thread_id),
        trusted_ids: Set(Some(trusted)),
        banned_ids: Set(Some(banned)),
        ..Default::default()
    };
    changes.update(&transaction).await?;
    transaction.commit().await
}

/// What came of giving a thread to another member.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Given {
    Done,
    /// Its owner changed since it was read.
    OwnerChanged,
    /// The member was banned from it meanwhile.
    Banned,
}

/// Gives the thread `read` to another member.
pub async fn give(db: &ADb, read: &PanelThread, member_id: &str) -> Result<Given, DbErr> {
    let transaction = db.begin().await?;
    let row = search!(Entity => ThreadId eq read.thread_id.as_str())
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let row = row.ok_or(DbErr::RecordNotUpdated)?;
    if row.owner_id != read.owner_id {
        return Ok(Given::OwnerChanged);
    }
    if row.banned_ids.iter().flatten().any(|id| id == member_id) {
        return Ok(Given::Banned);
    }
    let mut trusted = row.trusted_ids.unwrap_or_default();
    trusted.retain(|id| id != member_id);
    let changes = ActiveModel {
        thread_id: Set(row.thread_id),
        owner_id: Set(member_id.to_string()),
        trusted_ids: Set(Some(trusted)),
        ..Default::default()
    };
    changes.update(&transaction).await?;
    transaction.commit().await?;
    Ok(Given::Done)
}
