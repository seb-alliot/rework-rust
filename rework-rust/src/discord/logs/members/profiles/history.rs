//! The names, the pictures and the tags a member had before (`memberHistoryService.ts`).
use runique::{
    prelude::*,
    sea_orm::{ActiveValue, DerivePartialModel},
};

use super::ActiveModel;
use base_database::{data_server::data_server, db::now};
use entities_measures::member_profile_history as history;
use entities_servers::member_profile::Entity;

/// Who the member was until now.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub(super) struct Before {
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    primary_guild_tag: Option<String>,
}

pub(super) async fn known(db: &ADb, data_id: &str, user_id: &str) -> Result<Option<Before>, DbErr> {
    search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .into_partial_model()
        .one(db)
        .await
}

/// Keeps what `after` changes.
pub(super) async fn note(
    db: &ADb,
    before: Before,
    after: &ActiveModel,
    (data_id, user_id): (&str, &str),
) -> Result<(), DbErr> {
    let fields = [
        ("username", before.username, &after.username),
        ("displayName", before.display_name, &after.display_name),
        ("avatar", before.avatar_url, &after.avatar_url),
        ("tag", before.primary_guild_tag, &after.primary_guild_tag),
    ];
    for (field, old, new) in fields {
        let ActiveValue::Set(new) = new else {
            continue;
        };
        note_one(
            db,
            (data_id, user_id),
            field,
            (old.as_deref(), new.as_deref()),
        )
        .await?;
    }
    Ok(())
}

/// Keeps the tag a member shows now, and the one before.
pub async fn note_tag(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    tags: (Option<&str>, Option<&str>),
) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
    note_one(db, (&data_id, user_id), "tag", tags).await
}

/// Nothing for what didn't change, or is already the last one kept.
async fn note_one(
    db: &ADb,
    (data_id, user_id): (&str, &str),
    field: &str,
    (old, new): (Option<&str>, Option<&str>),
) -> Result<(), DbErr> {
    let (old, new) = (written(old), written(new));
    if old == new {
        return Ok(());
    }
    let last = search!(history::Entity =>
        GuildId eq data_id, UserId eq user_id, Field eq field, desc RecordedAt)
    .first(db)
    .await?;
    if last.is_some_and(|last| last.new_value == new) {
        return Ok(());
    }
    let row = history::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        field: Set(field.to_string()),
        old_value: Set(old),
        new_value: Set(new),
        recorded_at: Set(now()),
    };
    history::Entity::insert(row)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

fn written(value: Option<&str>) -> Option<String> {
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    value.map(str::to_string)
}
