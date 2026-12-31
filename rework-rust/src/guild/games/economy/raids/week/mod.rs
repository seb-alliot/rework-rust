//! The week of the raid: planned, opened, then closed once its teams are paid
//! (`runRaidCycle` of `rpgRaidService.ts`). What Discord shows of it is in `discord_tower`.
mod closing;
mod opening;

use runique::prelude::*;

pub use self::{
    closing::{Settling, announce_again, over},
    opening::{Raising, open_due, plan_next},
};
use base_database::data_server::data_servers_of;
use entities_games::{
    economy_config::{Entity as AllSettings, Model as Settings},
    rpg_raid::{Entity, Model as Raid},
};

const RESOLVED: &str = "RESOLVED";

/// What the cycle goes over, server by server.
trait OfServer: Sized + Send + Sync {
    fn guild_id(&self) -> &str;

    /// Only the `rows` of the servers `is_ours`, without what a server had before it joined
    /// a network.
    // Bot: the settings a server had before it joined one ran the raid of its main server
    // again, by rules nobody sees any more.
    fn followed(
        rows: Vec<Self>,
        db: &ADb,
        is_ours: fn(&str) -> bool,
    ) -> impl Future<Output = Vec<Self>> + Send {
        async move {
            let ids: Vec<&str> = rows.iter().map(Self::guild_id).collect();
            let data_ids = data_servers_of(db, &ids, Entity).await;
            let rows = rows.into_iter().filter(|row| {
                let id = row.guild_id();
                is_ours(id) && data_ids.get(id).is_none_or(|data_id| data_id == id)
            });
            rows.collect()
        }
    }
}

impl OfServer for Settings {
    fn guild_id(&self) -> &str {
        &self.guild_id
    }
}

impl OfServer for Raid {
    fn guild_id(&self) -> &str {
        &self.guild_id
    }
}

/// The settings of the servers `is_ours` that fight raids.
pub async fn servers_on(db: &ADb, is_ours: fn(&str) -> bool) -> Result<Vec<Settings>, DbErr> {
    let on = search!(AllSettings => Enabled eq true, RaidEnabled eq true)
        .all(db)
        .await?;
    Ok(Settings::followed(on, db, is_ours).await)
}
