//! All the settings of the module. In a network, each server has its own.
mod server;

use runique::prelude::*;

pub use self::server::ServerSettings;
use crate::{
    acting::{StaffRight, StaffRights},
    names::named,
    ownership::Ownership,
    presentation::Presentation,
    reservation::Reservation,
};
use base_database::db::create_or_change;
use base_redis::shared_with_bot::forget_server_at_once;
use entities_channels::temp_voice_mod_permissions_config::{ActiveModel, Column, Entity, Model};

named! {
    /// Where the owner of a new channel is mentioned.
    #[derive(Default)]
    OwnerMention {
        #[default]
        InPanel = "panel",
        /// In a message of its own above the panel.
        Apart = "message",
        Nowhere = "none",
    }
}

/// The settings of the panel, the reservations and the ownership.
#[derive(Clone, Default)]
pub struct ModuleSettings {
    pub staff_rights: StaffRights,
    /// Whether a click changes the private message already there instead of adding one.
    pub is_compact: bool,
    pub reservation: Reservation,
    /// That of the server: [`Presentation::in_channel`] gives that of a channel.
    pub presentation: Presentation,
    /// Whether what each generator shows its own way counts.
    pub differs_by_generator: bool,
    pub ownership: Ownership,
    pub owner_mention: OwnerMention,
}

impl ModuleSettings {
    fn of(saved: &Model) -> Self {
        let mention = saved.owner_mention_placement.to_lowercase();
        Self {
            staff_rights: StaffRights::of(saved),
            is_compact: saved.panel_compact_mode,
            reservation: Reservation::of(saved),
            presentation: Presentation::of(saved),
            differs_by_generator: saved.per_generator_presentation,
            ownership: Ownership::of(saved),
            owner_mention: OwnerMention::named(&mention).unwrap_or_default(),
        }
    }

    /// Unreadable, they are the usual ones: the staff keeps its buttons during an outage.
    /// But no channel goes for being empty then, as it wouldn't come back.
    pub async fn read(db: &ADb, guild_id: &str) -> Self {
        match search!(Entity => GuildId eq guild_id).first(db).await {
            Ok(saved) => saved.as_ref().map(Self::of).unwrap_or_default(),
            Err(error) => {
                tracing::warn!(%error, guild_id, "réglages des vocaux temporaires illisibles : valeurs habituelles");
                let mut usual = Self::default();
                usual.ownership.removes_empty = false;
                usual
            }
        }
    }
}

/// Leaves to the staff the rights in `given`, and the others to the administrators. All are
/// written: without a row, they are all given.
pub async fn save_staff_rights(
    engine: &AEngine,
    guild_id: &str,
    given: &[StaffRight],
) -> Result<(), DbErr> {
    let is_given = |right| Set(given.contains(&right));
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        can_rename: is_given(StaffRight::Rename),
        can_change_limit: is_given(StaffRight::Limit),
        can_lock: is_given(StaffRight::Lock),
        can_change_write_mode: is_given(StaffRight::ChangeWriteMode),
        can_reserve: is_given(StaffRight::Reserve),
        can_kick_or_ban: is_given(StaffRight::KickOrBan),
        can_transfer: is_given(StaffRight::Transfer),
        ..Default::default()
    };
    create_or_change(&engine.db, row, &[Column::GuildId]).await?;
    // The dashboard keeps them for a minute.
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}
