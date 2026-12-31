//! An administrator who reads the name of an author: each time is kept.
use runique::{prelude::*, sea_orm::TransactionTrait};

use super::{
    Place,
    shown::staff_line,
    targets::{Target, find},
};
use crate::settings::Settings;
use base_database::{
    data_server::data_server,
    db::{now, short_id},
};
use base_writing::bot_texts::said_with;
use entities_community_life::{
    confession::{ActiveModel, Column, Entity},
    confession_reveal as reveal,
};

pub struct Author {
    pub user_id: String,
    pub content: String,
}

/// Who wrote it, once it is written that `admin_id` asked. `None` for what isn't of the
/// server. That they are an administrator is for the caller to check.
pub async fn reveal(
    place: Place<'_>,
    target: &Target,
    admin_id: &str,
    reason: Option<&str>,
) -> Result<Option<Author>, DbErr> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let Some(found) = find(db, guild_id, target).await? else {
        return Ok(None);
    };
    let data_id = data_server(db, guild_id).await;
    let transaction = db.begin().await?;
    reveal::ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id),
        confession_id: Set(found.confession.id.clone()),
        reply_id: Set(found.reply_id()),
        revealed_by: Set(admin_id.to_string()),
        reason: Set(reason.map(String::from)),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    if !found.is_reply() {
        Entity::update_many()
            .set(ActiveModel {
                revealed_at: Set(Some(now())),
                revealed_by: Set(Some(admin_id.to_string())),
                ..Default::default()
            })
            .filter(Column::Id.eq(found.id()))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let settings = Settings::read_or_usual(db, guild_id).await?;
    let staff = format!("<@{admin_id}>");
    let label = found.label(place.lang);
    let line = said_with(
        place.lang,
        "conf_log_revealed",
        &[("target", &label), ("staff", &staff)],
    );
    staff_line(place, &settings, line, reason).await;
    Ok(Some(Author {
        user_id: found.author_id().to_string(),
        content: found.content().to_string(),
    }))
}
