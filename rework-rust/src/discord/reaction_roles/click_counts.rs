//! The roles taken and given back by the buttons, counted by day for the statistics. Only
//! the clicks count: a role given by hand says nothing of what the members like.
//!
//! Each click is added to its line at once. The TypeScript bot keeps them a minute in
//! memory, and loses them when the database doesn't answer or the bot stops.
use runique::prelude::*;
use sea_query::{Alias, OnConflict};

use base_database::db::now;
use entities_measures::reaction_role_daily_stat::{ActiveModel, Column, Entity};

#[derive(Clone, Copy)]
pub enum Change {
    Added,
    Removed,
}

/// Counts the changes of one click, each of another role.
pub async fn count(db: &ADb, guild_id: &str, menu_id: &str, changes: Vec<(String, Change)>) {
    if changes.is_empty() {
        return;
    }
    let date_key = Utc::now().format("%Y-%m-%d").to_string();
    let lines = changes.into_iter().map(|(role_id, change)| {
        let is_added = matches!(change, Change::Added);
        ActiveModel {
            guild_id: Set(guild_id.to_string()),
            date_key: Set(date_key.clone()),
            menu_id: Set(menu_id.to_string()),
            role_id: Set(role_id),
            added: Set(i32::from(is_added)),
            removed: Set(i32::from(!is_added)),
            updated_at: Set(now()),
            ..Default::default()
        }
    });
    let written = Entity::insert_many(lines)
        .on_conflict(added_up())
        .exec_without_returning(db)
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, guild_id, menu_id, "clic de rôle non compté");
    }
}

/// Two bots write the same lines: the query itself adds up.
fn added_up() -> OnConflict {
    OnConflict::columns([
        Column::GuildId,
        Column::DateKey,
        Column::MenuId,
        Column::RoleId,
    ])
    .value(Column::Added, sum(Column::Added))
    .value(Column::Removed, sum(Column::Removed))
    .update_column(Column::UpdatedAt)
    .to_owned()
}

fn sum(column: Column) -> Expr {
    use sea_query::ExprTrait;

    let there = Expr::col(column.as_column_ref());
    there.add(Expr::col((Alias::new("excluded"), column)))
}
