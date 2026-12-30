//! The numbers on the buttons of the published menus, written again when a role changes
//! hands.
use runique::prelude::*;

use super::{
    menu_buttons::{forget_messages, role_ids},
    message::{members_by_role_now, message_of},
};
use base_discord::{
    DiscordError,
    requests::{messages, pace::patiently},
    server_content::emojis::Emojis,
};
use entities_community_life::reaction_role_menu::{Entity, Model};
use guild_core::language;

/// The published menus that show numbers and have one of `changed`; all those that show
/// numbers when what changed isn't known.
pub async fn menus_to_recount(
    db: &ADb,
    guild_id: &str,
    changed: Option<&HashSet<String>>,
) -> Result<Vec<String>, DbErr> {
    let menus = search!(Entity => GuildId eq guild_id, ShowCounts eq true, MessageId not_null)
        .all(db)
        .await?;
    let is_touched = |menu: &Model| {
        changed.is_none_or(|changed| role_ids(menu).any(|role_id| changed.contains(role_id)))
    };
    let touched = menus.into_iter().filter(is_touched);
    Ok(touched.map(|menu| menu.id).collect())
}

/// Writes the menus again with their numbers of now. Discord seldom gives these: it is
/// asked once for all the menus, and waited for.
pub async fn recount(engine: &AEngine, guild_id: &str, menu_ids: Vec<String>) -> Result<(), DbErr> {
    let sizes = match patiently(members_by_role_now(guild_id)).await {
        Ok(sizes) => sizes,
        Err(error) => {
            tracing::warn!(%error, guild_id, "membres par rôle illisibles");
            return Ok(());
        }
    };
    // Read after the wait: the staff may have changed or removed them meanwhile.
    let menus = search!(
        Entity => GuildId eq guild_id, ShowCounts eq true, MessageId not_null, Id in (menu_ids)
    )
    .all(&engine.db)
    .await?;
    let lang = language::spoken_on(&engine.db, guild_id).await;
    let emojis = Emojis::of_discord().await;
    for menu in &menus {
        let known = menu.message_id.as_deref();
        let Some(message_id) = known.filter(|id| !id.is_empty()) else {
            continue;
        };
        let message = message_of(menu, lang, &emojis, &sizes);
        match patiently(messages::edit(&menu.channel_id, message_id, &message)).await {
            Ok(()) => {}
            // Never posted again: the staff may have removed it on purpose. It isn't asked
            // for at each change any more.
            Err(DiscordError::Refused(404)) => {
                forget_messages(&engine.db, guild_id, vec![message_id.to_string()]).await?;
            }
            Err(error) => {
                tracing::warn!(%error, menu_id = %menu.id, "nombres du menu de rôles non mis à jour");
            }
        }
    }
    Ok(())
}
