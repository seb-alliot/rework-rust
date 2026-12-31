//! A softban the staff asked for: they have to know when the member stays banned.
// Bot: sanction.ts, the subcommand `softban`.
use runique::prelude::*;

use super::{Deed, Order, record, record_done};
use base_discord::{DiscordError, members::sanctions};
use base_web::response::Failure;
use entities_sanctions::sanction;
use guild_core::network::data_server_of;

/// As long as Discord allows: seven days.
const ERASED_SECONDS: u32 = 7 * 24 * 3600;

pub enum NotDone {
    /// Banned, then not let back in: nothing is written in the record.
    StillBanned,
    Failed(Failure),
}

impl From<DiscordError> for NotDone {
    fn from(error: DiscordError) -> Self {
        Self::Failed(error.into())
    }
}

/// Bans the member with what they wrote in the last seven days, then lets them back in,
/// each with its reason in the journal of Discord. `None` when it is done but couldn't be
/// written.
pub async fn softban(
    db: &ADb,
    order: Order<'_>,
    ban_reason: &str,
    unban_reason: &str,
) -> Result<Option<sanction::Model>, NotDone> {
    let (guild_id, user_id) = (order.guild_id, order.target.id.as_str());
    sanctions::ban(guild_id, user_id, ERASED_SECONDS, ban_reason).await?;
    if let Err(error) = sanctions::unban(guild_id, user_id, unban_reason).await {
        tracing::error!(%error, guild_id, user_id, "membre resté banni après un softban");
        return Err(NotDone::StillBanned);
    }
    let data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let deed = Deed::Softban {
        erased_seconds: ERASED_SECONDS,
    };
    Ok(record_done(db, &data_id, order, deed, &record::kind_of(deed)).await)
}
