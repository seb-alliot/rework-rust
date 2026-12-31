//! An account moved from a clan to another, never left in both nor in none.
use runique::{prelude::*, translation::Lang};

use super::snapshot::Clan;
use base_discord::members::roles;

/// Takes the role of `from`, then gives that of `to`. Refused the second, the
/// member gets the first one back: without a clan they would earn nothing more, and
/// nobody would notice.
pub async fn switch(
    guild_id: &str,
    user_id: &str,
    from: &Clan,
    to: &Clan,
    lang: &Lang,
    reason: &str,
) -> bool {
    if let Err(error) = roles::take(guild_id, user_id, &from.role_id, reason).await {
        tracing::warn!(%error, guild_id, user_id, "ancien clan non retiré");
        return false;
    }
    let Err(error) = roles::give(guild_id, user_id, &to.role_id, reason).await else {
        return true;
    };
    tracing::warn!(%error, guild_id, user_id, "nouveau clan non donné");
    let back = lang.get("bot.x3_clanrebalance_return_reason");
    let back = back.replace("{reason}", reason);
    if let Err(error) = roles::give(guild_id, user_id, &from.role_id, &back).await {
        tracing::error!(%error, guild_id, user_id, "membre laissé sans clan");
    }
    false
}
