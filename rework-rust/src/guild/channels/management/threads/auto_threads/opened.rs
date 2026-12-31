//! The threads the bot opened by itself: their number in the configuration, and who may
//! rename them (`canRenameAutoThread`).
use runique::{aliases::ADb, prelude::*, sea_orm::ExprTrait};

use base_database::db::now;
use entities_channels::{
    auto_thread_config::{self, Column, Entity},
    auto_thread_created,
};

/// Counts one more thread for the configuration, and gives its number: two messages at
/// once never get the same. `None` when the configuration is off or gone meanwhile.
pub async fn take_number(db: &ADb, config_id: &str) -> Result<Option<i32>, DbErr> {
    let counted = Entity::update_many()
        .col_expr(Column::ThreadCount, Expr::col(Column::ThreadCount).add(1))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(config_id))
        .filter(Column::Enabled.eq(true))
        .exec_with_returning(db)
        .await?;
    Ok(counted.first().map(|config| config.thread_count))
}

/// Discord refused the thread `number`: the next one takes it, unless another was counted
/// since.
pub async fn give_back_number(db: &ADb, config_id: &str, number: i32) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::ThreadCount, Expr::value(number - 1))
        .filter(Column::Id.eq(config_id))
        .filter(Column::ThreadCount.eq(number))
        .exec(db)
        .await?;
    Ok(())
}

/// Keeps who wrote the message the thread was opened on.
pub async fn remember(
    db: &ADb,
    guild_id: &str,
    thread_id: String,
    config_id: &str,
    author_id: String,
) -> Result<(), DbErr> {
    auto_thread_created::Entity::insert(auto_thread_created::ActiveModel {
        thread_id: Set(thread_id),
        guild_id: Set(guild_id.to_string()),
        config_id: Set(config_id.to_string()),
        author_id: Set(author_id),
        created_at: Set(now()),
    })
    .exec_without_returning(db)
    .await?;
    Ok(())
}

/// Why a member can't rename a thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameRefusal {
    /// The bot didn't open it by itself.
    NotAutoThread,
    NotAllowed,
}

/// Whether the member may rename the thread. Who manages the threads of the channel,
/// `is_moderator`, always may; its author and the others as its configuration says.
pub async fn may_rename(
    db: &ADb,
    thread_id: &str,
    member_id: &str,
    is_moderator: bool,
) -> Result<Result<(), RenameRefusal>, DbErr> {
    let opened: Option<(String, String)> = auto_thread_created::Entity::find()
        .inner_join(auto_thread_config::Entity)
        .select_only()
        .column(auto_thread_created::Column::AuthorId)
        .column(Column::RenamePermission)
        .filter(auto_thread_created::Column::ThreadId.eq(thread_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some((author_id, who_may)) = opened else {
        return Ok(Err(RenameRefusal::NotAutoThread));
    };
    let is_allowed = is_moderator
        || match who_may.as_str() {
            "everyone" => true,
            "author_and_moderators" => author_id == member_id,
            _ => false,
        };
    Ok(if is_allowed {
        Ok(())
    } else {
        Err(RenameRefusal::NotAllowed)
    })
}
