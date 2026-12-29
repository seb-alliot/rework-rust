//! The accounts the staff confirmed to be one member's.
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};

use entities_sanctions::linked_account::{Column, Entity, LinkedAccountStatus};

/// `user_id` and every account linked to it, directly or through another one:
/// they count as a single member, who would otherwise spread their warnings
/// over several profiles.
async fn of_member(db: &ADb, data_id: &str, user_id: &str) -> Result<Vec<String>, DbErr> {
    let mut accounts = vec![user_id.to_string()];
    let mut found_last = accounts.clone();
    // Each round only asks about the accounts the round before found.
    while !found_last.is_empty() {
        let links: Vec<(String, String)> = Entity::find()
            .select_only()
            .columns([Column::User1Id, Column::User2Id])
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::Status.eq(LinkedAccountStatus::Validated))
            .filter(
                Condition::any()
                    .add(Column::User1Id.is_in(found_last.iter().map(String::as_str)))
                    .add(Column::User2Id.is_in(found_last.iter().map(String::as_str))),
            )
            .into_tuple()
            .all(db)
            .await?;
        found_last.clear();
        for account in links
            .into_iter()
            .flat_map(|(first, second)| [first, second])
        {
            if !accounts.contains(&account) {
                accounts.push(account.clone());
                found_last.push(account);
            }
        }
    }
    Ok(accounts)
}

/// The same, the member alone when the links can't be read.
pub async fn of_member_or_alone(db: &ADb, data_id: &str, user_id: &str) -> Vec<String> {
    of_member(db, data_id, user_id)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "comptes liés illisibles");
            vec![user_id.to_string()]
        })
}
