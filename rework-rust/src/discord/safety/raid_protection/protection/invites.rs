//! What the server asks of the invitations its members make.
use runique::prelude::*;

use super::{Asked, mark};
use crate::settings;
use base_discord::requests::messages::Embed;
use discord_shared::checks::failures::Failed;
use entities_protection::raid_protection_config::ActiveModel;
use guild_raid_protection::emergency::on_server;

impl Asked<'_> {
    /// An option left out keeps what the server had.
    pub async fn watch_invites(&self) -> Result<Embed, Failed> {
        let known = settings::read(&self.call.engine.db, self.guild_id).await?;
        let mut exempt = known.and_then(|known| known.invite_bypass_role_ids);
        if let Some(role_id) = self.role_id("exempt-role") {
            let roles = exempt.get_or_insert_default();
            if !roles.contains(&role_id) {
                roles.push(role_id);
            }
        }
        let exempt = exempt.unwrap_or_default();

        let mut changes = ActiveModel {
            invite_guard_enabled: Set(true),
            invite_bypass_role_ids: Set(Some(exempt.clone())),
            ..Default::default()
        };
        if let Some(is_on) = self.call.boolean("single-use") {
            changes.invite_require_unitary = Set(is_on);
        }
        if let Some(is_on) = self.call.boolean("approval") {
            changes.invite_validation_enabled = Set(is_on);
        }
        if let Some(count) = self.number("spam-threshold") {
            changes.invite_spam_threshold = Set(count);
        }
        if let Some(seconds) = self.number("spam-window") {
            changes.invite_spam_window_sec = Set(seconds);
        }
        if let Some(channel_id) = self.channel_id("alert-channel") {
            changes.invite_alert_channel_id = Set(Some(channel_id));
        }
        let saved = self.save(changes).await?;

        let threshold = saved.invite_spam_threshold.to_string();
        let window = saved.invite_spam_window_sec.to_string();
        let roles: Vec<String> = exempt.iter().map(|id| format!("<@&{id}>")).collect();
        let roles = if roles.is_empty() {
            self.said("invites_no_exempt", &[])
        } else {
            roles.join(", ")
        };
        let values = [
            ("single", mark(saved.invite_require_unitary)),
            ("validation", mark(saved.invite_validation_enabled)),
            ("threshold", threshold.as_str()),
            ("window", window.as_str()),
            ("roles", roles.as_str()),
        ];
        let description = self.said("invites_on_desc", &values);
        Ok(self.done("invites_on_title", description).await)
    }

    /// The emergency ends with the rest.
    pub async fn stop_watching_invites(&self) -> Result<Embed, Failed> {
        let changes = ActiveModel {
            invite_guard_enabled: Set(false),
            invite_emergency_enabled: Set(false),
            ..Default::default()
        };
        self.save(changes).await?;
        Ok(self.done("invites_off_title", String::new()).await)
    }

    pub async fn turn_invite_emergency(&self) -> Result<Embed, Failed> {
        let is_on = self.call.boolean("active").unwrap_or(false);
        let engine = &self.call.engine;
        let turned = on_server::turn_invite_emergency(engine, self.guild_id, is_on).await;
        let (_, removed) = turned?;
        let (title, description) = if is_on {
            let count = removed.to_string();
            let told = self.said("emergency_on_desc", &[("count", &count)]);
            ("emergency_on_title", told)
        } else {
            ("emergency_off_title", self.said("emergency_off_desc", &[]))
        };
        Ok(self.done(title, description).await)
    }
}
