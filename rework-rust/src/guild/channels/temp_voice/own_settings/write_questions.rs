//! When the mode of a channel changes, its owner is asked in private what becomes of the
//! exception of each member there, unless they said not to be asked about them again.
use runique::{prelude::*, sea_orm::TransactionTrait};

use base_database::{data_server::data_server_of, db::create_or_change};
use entities_servers::member_profile::{ActiveModel, Column, Entity};

fn ids(saved: Option<&serde_json::Value>) -> Vec<String> {
    let saved = saved.and_then(serde_json::Value::as_array);
    let ids = saved.into_iter().flatten().filter_map(|id| id.as_str());
    ids.map(str::to_string).collect()
}

/// The members `owner_id` is no longer asked about. Unreadable, they are asked about all.
pub async fn not_asked_about(db: &ADb, guild_id: &str, owner_id: &str) -> Vec<String> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let profile = search!(Entity => GuildId eq data_id.as_str(), UserId eq owner_id);
    match profile.first(db).await {
        Ok(profile) => {
            let saved = profile.and_then(|profile| profile.temp_voice_write_no_ask);
            ids(saved.as_ref())
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, owner_id, "« Ne plus demander » illisible");
            Vec::new()
        }
    }
}

/// Whether `owner_id` is asked again about `member_id`.
pub async fn ask_about(
    db: &ADb,
    guild_id: &str,
    owner_id: &str,
    member_id: &str,
    is_asked: bool,
) -> Result<(), DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let transaction = db.begin().await?;
    // Written before it is read: two answers at once would lose one of them.
    let profile = ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(owner_id.to_string()),
        ..Default::default()
    };
    let key = [Column::GuildId, Column::UserId];
    let profile = create_or_change(&transaction, profile, &key).await?;
    let mut members = ids(profile.temp_voice_write_no_ask.as_ref());
    members.retain(|id| id != member_id);
    if !is_asked {
        members.push(member_id.to_string());
    }
    let mut profile: ActiveModel = profile.into();
    profile.temp_voice_write_no_ask = Set(Some(serde_json::json!(members)));
    profile.update(&transaction).await?;
    transaction.commit().await
}
