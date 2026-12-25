//! The names and the pictures of the members in the rankings.
use runique::{prelude::*, utils::aliases::ADb};

use base::discord::people::identities::{self, Identity};
use entities_servers::member_profile as profile;
use guild_core::network::data_server;

/// The width of the pictures beside the names.
pub(super) const AVATAR_SIZE: u16 = 64;

/// Who `user_ids` are: as the server knows them, else by the name of the
/// account their profile kept.
pub(super) async fn identities_of(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, Identity>, DbErr> {
    let mut known = identities::of_members(db, guild_id, user_ids, AVATAR_SIZE).await?;
    let unknown: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|id| !known.contains_key(*id))
        .collect();
    if unknown.is_empty() {
        return Ok(known);
    }
    let accounts = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::Username,
            profile::Column::AvatarUrl,
        ])
        .filter(profile::Column::GuildId.eq(data_server(db, guild_id).await))
        .filter(profile::Column::UserId.is_in(unknown))
        .filter(profile::Column::Username.is_not_null())
        .into_tuple::<(String, String, Option<String>)>()
        .all(db)
        .await?;
    for (user_id, name, avatar_url) in accounts {
        let avatar_url = avatar_url.map(|address| identities::resized(address, AVATAR_SIZE));
        known.insert(user_id, Identity { name, avatar_url });
    }
    Ok(known)
}

/// The same without those who left the server: the bot only names the members
/// still there.
pub(super) async fn identities_still_there(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, Identity>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let gone: Vec<String> = profile::Entity::find()
        .select_only()
        .column(profile::Column::UserId)
        .filter(profile::Column::GuildId.eq(data_server(db, guild_id).await))
        .filter(profile::Column::UserId.is_in(user_ids.iter().copied()))
        .filter(profile::Column::GuildLeftAt.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let there: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|id| !gone.iter().any(|gone| gone == id))
        .collect();
    identities_of(db, guild_id, &there).await
}
