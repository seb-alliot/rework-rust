//! The account of `eihwaz_users` Runique signs a member in with: one for each
//! Discord identifier, made the first time they sign in.
use entities_kotbo_admin::discord_account;
use runique::{
    aliases::ADb,
    auth::user::Model as Account,
    chrono::Utc,
    prelude::*,
    sea_orm::{ActiveModelTrait, DbErr, Set},
    security::password::unusable_hash,
};

pub async fn account_of(db: &ADb, discord_id: &str) -> Result<Account, DbErr> {
    let id = match known(db, discord_id).await? {
        Some(id) => id,
        None => match new_account(discord_id).insert(db).await {
            Ok(account) => account.id,
            // Signing in twice at once: the other one made it first.
            Err(error) => known(db, discord_id).await?.ok_or(error)?,
        },
    };
    BuiltinUserEntity::find_by_id(db, id)
        .await
        .ok_or_else(|| DbErr::RecordNotFound("eihwaz_users".to_string()))
}

async fn known(db: &ADb, discord_id: &str) -> Result<Option<Pk>, DbErr> {
    let account = search!(discord_account::Entity => IdDiscord eq discord_id)
        .first(db)
        .await?;
    Ok(account.map(|account| account.id))
}

/// Discord gives no address, and a name there can change hands: both columns,
/// unique and required, hold the identifier. No password opens the account.
fn new_account(discord_id: &str) -> discord_account::ActiveModel {
    discord_account::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        username: Set(discord_id.to_string()),
        email: Set(format!("{discord_id}@discord.invalid")),
        password: Set(unusable_hash()),
        is_active: Set(true),
        activated_at: Set(Some(Utc::now().naive_utc())),
        id_discord: Set(Some(discord_id.to_string())),
        ..Default::default()
    }
}
