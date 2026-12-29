//! The part of a level Discord does, once it is saved.
use runique::prelude::tracing;

use super::{Change, everyones};
use crate::emergency;
use base_discord::{
    rights::permissions::{MANAGE_MESSAGES, SEND_MESSAGES},
    server_content::{
        role_changes::{self, RoleSettings},
        server,
        server_settings::{self, ServerSettings},
    },
};
use entities_protection::raid_protection_config::Model;
use guild_moderation::bot_texts::said;

/// The most roles named in a warning.
const MOST_NAMED: usize = 10;

impl Change<'_> {
    pub(super) async fn verify(&mut self, wanted: Option<u8>) {
        let Some(wanted) = wanted else {
            return;
        };
        let guild_id = self.server.id();
        if self.server.protection.verification_level != usize::from(wanted) {
            let number = self.level.number().to_string();
            let reason = [("level", number.as_str())];
            let reason = said(self.lang, "x8_shield_verification_reason", &reason);
            let settings = ServerSettings {
                verification_level: Some(wanted),
                ..ServerSettings::default()
            };
            if let Err(error) = server_settings::edit(guild_id, &settings, &reason).await {
                tracing::warn!(%error, guild_id, "vérification Discord non modifiée par Shield");
                self.warn("verification");
                return;
            }
        }
        if self.level.number() == 5 {
            self.undo.verification_before = None;
        }
    }

    /// Has Discord close or open the private messages and the arrivals, as saved.
    pub(super) async fn close(&mut self, was: &Model, saved: &Model, user_id: &str) {
        let has_messages_changed = was.dm_lock_enabled != saved.dm_lock_enabled;
        let has_raid_changed = was.raid_mode_active != saved.raid_mode_active;
        if (has_messages_changed || has_raid_changed)
            && let Err(error) = emergency::close_as_set(saved).await
        {
            let guild_id = self.server.id();
            tracing::warn!(%error, guild_id, "MP ou arrivées non fermés par Shield");
            if has_messages_changed && saved.dm_lock_enabled {
                self.warn("dm_lock");
            }
        }
        if has_raid_changed {
            emergency::tell_raid_mode(self.db, saved, user_id).await;
        }
    }

    /// Takes `taken` from everybody, or gives back what Shield took: a permission the staff
    /// took meanwhile stays taken.
    pub(super) async fn lock(&mut self, taken: Option<u128>) {
        let everyone = everyones(self.server);
        if let Some(taken) = taken {
            let reason = said(self.lang, "x8_shield_lock_reason", &[]);
            if !self.give_everyone(everyone & !taken, &reason).await {
                self.undo.locked_bits = None;
                self.warn("lock_failed");
            }
            let still = self.still_talking().await;
            if !still.is_empty() {
                let named: Vec<String> = still.iter().map(|id| format!("<@&{id}>")).collect();
                let leaks = named.join(", ");
                let leaks = [("roles", leaks.as_str())];
                self.warnings
                    .push(said(self.lang, "x8_shield_warn_leaks", &leaks));
            }
            return;
        }
        if self.level.number() == 1 {
            return;
        }
        let Some(locked) = &self.undo.locked_bits else {
            return;
        };
        let locked: u128 = locked.parse().unwrap_or(0);
        let number = self.level.number().to_string();
        let reason = [("level", number.as_str())];
        let reason = said(self.lang, "x8_shield_unlock_reason", &reason);
        if self.give_everyone(everyone | locked, &reason).await {
            self.undo.locked_bits = None;
        } else {
            self.warn("unlock_failed");
        }
    }

    async fn give_everyone(&self, permissions: u128, reason: &str) -> bool {
        let guild_id = self.server.id();
        let settings = RoleSettings {
            permissions: Some(permissions),
            ..RoleSettings::default()
        };
        // The role everybody has carries the identifier of the server.
        role_changes::edit(guild_id, guild_id, &settings, reason)
            .await
            .inspect_err(|error| tracing::warn!(%error, guild_id, "@everyone non modifié"))
            .is_ok()
    }

    /// The roles, besides the moderators', that still let somebody write in a locked server.
    async fn still_talking(&self) -> Vec<&str> {
        let guild_id = self.server.id();
        let sizes = server::ask_role_sizes(guild_id).await;
        let sizes = sizes
            .inspect_err(|error| tracing::warn!(%error, guild_id, "tailles des rôles illisibles"))
            .ok();
        // One whose size is unknown may be held.
        let is_held = |id: &str| {
            let sizes = sizes.as_ref();
            sizes.is_none_or(|sizes| sizes.get(id).is_some_and(|size| *size > 0))
        };
        let roles = self.server.roles.iter().filter(|role| {
            !self.server.is_everyone(role)
                && !role.managed
                && role.grants(SEND_MESSAGES)
                && !role.grants(MANAGE_MESSAGES)
                && is_held(&role.id)
        });
        roles
            .map(|role| role.id.as_str())
            .take(MOST_NAMED)
            .collect()
    }
}
