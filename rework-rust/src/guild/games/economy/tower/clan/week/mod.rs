//! The week of the clan tower: opened, ended, its podium paid (`runClanTowerCycle` of
//! `rpgClanTowerService.ts`). What Discord shows of it is in `discord_tower`.
mod closing;
mod opening;

use runique::prelude::*;

pub use self::{
    closing::{Award, Closed, close, over},
    opening::mark_announced,
};
use super::Settings;
use crate::tower::climbs::clan_settings_of;
use base_database::data_server::data_server_of;
use entities_games::{
    rpg_clan_tower_config::{Column as Setting, Entity as AllSettings, Model},
    rpg_clan_tower_event::Entity,
};

const OPEN: &str = "OPEN";
const CLOSED: &str = "CLOSED";

/// The tower of the clans of a server. In a network its settings are the server's own, but
/// its weeks are shared.
pub struct ClanTower {
    guild_id: String,
    data_id: String,
    row: Model,
}

impl ClanTower {
    /// `None` when the server has just turned it off.
    pub async fn of(db: &ADb, guild_id: String) -> Result<Option<Self>, DbErr> {
        let row = clan_settings_of(db, &guild_id).await?;
        let Some(row) = row.filter(|row| row.enabled) else {
            return Ok(None);
        };
        let data_id = data_server_of(db, &guild_id, Entity).await;
        Ok(Some(Self {
            guild_id,
            data_id,
            row,
        }))
    }

    /// Its settings, without the floors drawn for it.
    pub fn settings(&self) -> Settings<'_> {
        Settings::of(Some(&self.row))
    }
}

/// The servers `is_ours` whose clans have a tower.
pub async fn servers_on(db: &ADb, is_ours: fn(&str) -> bool) -> Result<Vec<String>, DbErr> {
    let on: Vec<String> = search!(AllSettings => Enabled eq true)
        .into_select()
        .select_only()
        .column(Setting::GuildId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(on.into_iter().filter(|id| is_ours(id)).collect())
}
