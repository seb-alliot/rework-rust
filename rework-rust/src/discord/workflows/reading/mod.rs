//! What a graph reads of its server. As in the TypeScript bot, what can't be read is absent:
//! a condition isn't worth failing a whole run.
// Bot: workflow/effects.ts, `createWorkflowEffects`.
mod members;
mod rankings;

use runique::prelude::DbErr;
use runique::translation::Lang;

use crate::effects::Around;
use base_database::db::read_column;
use base_redis::server_language;
use base_scheduling::time_zones::zone_of;
use discord_shared::language;
use entities_servers::guild;
use guild_workflows::effects::ServerInfo;

pub use guild_workflows::checking::found::{self, channel, role};
pub use members::{level, member, member_value, risk};
pub use rankings::rankings;

pub async fn server_info(around: &Around<'_>) -> Result<ServerInfo, DbErr> {
    let owner = (guild::Column::Id, around.here);
    let zone: Option<String> =
        read_column::<guild::Entity, _>(&around.engine.db, guild::Column::Timezone, owner).await?;
    Ok(ServerInfo {
        name: around.server.name.clone(),
        member_count: around.server.member_count.unwrap_or_default(),
        zone: zone_of(zone.as_deref()),
    })
}

/// The language the bot speaks on the server.
pub async fn spoken(around: &Around<'_>) -> Lang {
    let chosen = server_language::chosen(around.engine, around.here).await;
    let declared = around.server.preferred_locale.as_deref();
    language::spoken(chosen.as_deref(), declared)
}
