//! The pronouns of a member, which Discord doesn't tell the bots: they are read in the names
//! of their roles (`pronouns.ts`), and each change is kept (`memberHistoryService.ts`).
use runique::prelude::*;

use super::known;
use base_database::db::now;
use entities_measures::member_profile_history::{ActiveModel, Entity};
use guild_core::network::data_server;

const FIELD: &str = "pronouns";
const FIRST_WORDS: [&str; 11] = [
    "il", "elle", "iel", "ielle", "ils", "elles", "he", "she", "they", "xe", "ze",
];

pub(super) async fn note(
    db: &ADb,
    guild: u64,
    member: u64,
    before: &[u64],
    after: &[u64],
) -> Result<(), DbErr> {
    let roles: HashSet<u64> = before.iter().chain(after).copied().collect();
    let names = known::role_names(guild, &roles).await;
    let (old, new) = (told_by(before, &names), told_by(after, &names));
    if old == new {
        return Ok(());
    }
    let guild_id = data_server(db, &guild.to_string()).await;
    let user_id = member.to_string();
    let (server, user) = (guild_id.as_str(), user_id.as_str());
    let last =
        search!(Entity => GuildId eq server, UserId eq user, Field eq FIELD, desc RecordedAt)
            .first(db)
            .await?;
    if last.is_some_and(|last| last.new_value == new) {
        return Ok(());
    }
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id),
        user_id: Set(user_id),
        field: Set(FIELD.to_string()),
        old_value: Set(old),
        new_value: Set(new),
        recorded_at: Set(now()),
    };
    Entity::insert(row).exec_without_returning(db).await?;
    Ok(())
}

/// In the order of the roles, which is always the same.
fn told_by(roles: &[u64], names: &HashMap<u64, String>) -> Option<String> {
    let names = roles.iter().filter_map(|id| names.get(id));
    let names = names.map(|name| name.trim()).filter(|name| is_one(name));
    let names = names.collect::<Vec<_>>().join(", ");
    (!names.is_empty()).then_some(names)
}

/// `il/lui`, `they / them`, `Elle`.
fn is_one(name: &str) -> bool {
    let mut words = name.split('/').map(str::trim);
    let first = words.next().unwrap_or_default().to_lowercase();
    let is_word = |word: &str| !word.is_empty() && word.chars().all(char::is_alphabetic);
    FIRST_WORDS.contains(&first.as_str()) && words.all(is_word)
}
