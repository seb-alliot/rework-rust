//! The switches that only write what the server chose.
use runique::prelude::*;

use super::Asked;
use crate::tag_role;
use base_discord::requests::messages::Embed;
use discord_shared::checks::failures::Failed;
use entities_protection::raid_protection_config::ActiveModel;

impl Asked<'_> {
    pub async fn turn_captcha(&self, is_on: bool) -> Result<Embed, Failed> {
        let mut changes = ActiveModel {
            captcha_enabled: Set(is_on),
            ..Default::default()
        };
        if !is_on {
            self.save(changes).await?;
            return Ok(self.done("captcha_off_title", String::new()).await);
        }
        let channel_id = self.channel_id("channel");
        let role_id = self.role_id("role");
        let channel = format!("<#{}>", channel_id.as_deref().unwrap_or_default());
        let role = format!("<@&{}>", role_id.as_deref().unwrap_or_default());
        changes.captcha_channel_id = Set(channel_id);
        changes.captcha_unverified_role_id = Set(role_id);
        changes.captcha_timeout_minutes = Set(self.number("timeout").unwrap_or(10));
        changes.captcha_max_attempts = Set(self.number("attempts").unwrap_or(3));
        changes.captcha_fail_action = Set(self.text_or("penalty", "KICK"));
        changes.captcha_log_channel_id = Set(self.channel_id("log-channel"));
        self.save(changes).await?;
        let values = [("role", role.as_str()), ("channel", channel.as_str())];
        let description = self.said("captcha_on_desc", &values);
        Ok(self.done("captcha_on_title", description).await)
    }

    pub async fn turn_anti_raid(&self, is_on: bool) -> Result<Embed, Failed> {
        let mut changes = ActiveModel {
            anti_raid_enabled: Set(is_on),
            ..Default::default()
        };
        if !is_on {
            self.save(changes).await?;
            return Ok(self.done("antiraid_off_title", String::new()).await);
        }
        changes.anti_raid_join_threshold = Set(self.number("threshold").unwrap_or(10));
        changes.anti_raid_join_window_sec = Set(self.number("window").unwrap_or(60));
        changes.anti_raid_action = Set(self.text_or("action", "LOCK"));
        changes.anti_raid_alert_channel_id = Set(self.channel_id("alert-channel"));
        changes.anti_raid_auto_disable_minutes = Set(self.number("duration").unwrap_or(30));
        let saved = self.save(changes).await?;
        let threshold = saved.anti_raid_join_threshold.to_string();
        let window = saved.anti_raid_join_window_sec.to_string();
        let values = [
            ("threshold", threshold.as_str()),
            ("window", window.as_str()),
            ("action", saved.anti_raid_action.as_str()),
        ];
        let description = self.said("antiraid_on_desc", &values);
        Ok(self.done("antiraid_on_title", description).await)
    }

    pub async fn turn_reports(&self, is_on: bool) -> Result<Embed, Failed> {
        let mut changes = ActiveModel {
            reports_enabled: Set(is_on),
            ..Default::default()
        };
        if !is_on {
            self.save(changes).await?;
            return Ok(self.done("reports_off_title", String::new()).await);
        }
        let channel_id = self.channel_id("channel");
        let channel = format!("<#{}>", channel_id.as_deref().unwrap_or_default());
        changes.reports_channel_id = Set(channel_id);
        changes.reports_cooldown_sec = Set(self.number("cooldown").unwrap_or(60));
        changes.reports_anonymous = Set(self.call.boolean("anonymous").unwrap_or(false));
        self.save(changes).await?;
        let description = self.said("reports_on_desc", &[("channel", &channel)]);
        Ok(self.done("reports_on_title", description).await)
    }

    pub async fn turn_scam_filter(&self, is_on: bool) -> Result<Embed, Failed> {
        let mut changes = ActiveModel {
            scam_filter_enabled: Set(is_on),
            ..Default::default()
        };
        if !is_on {
            self.save(changes).await?;
            return Ok(self.done("scam_off_title", String::new()).await);
        }
        changes.scam_filter_action = Set(self.text_or("action", "DELETE_AND_TIMEOUT"));
        changes.scam_filter_alert_channel_id = Set(self.channel_id("alert-channel"));
        changes.vision_enabled = Set(self.call.boolean("images").unwrap_or(true));
        self.save(changes).await?;
        let description = self.said("scam_on_desc", &[]);
        Ok(self.done("scam_on_title", description).await)
    }

    pub async fn turn_tag_role(&self, is_on: bool) -> Result<Embed, Failed> {
        let mut changes = ActiveModel {
            tag_role_enabled: Set(is_on),
            ..Default::default()
        };
        if !is_on {
            self.save(changes).await?;
            return Ok(self.done("tagrole_off_title", String::new()).await);
        }
        let role_id = self.role_id("role");
        let role = format!("<@&{}>", role_id.as_deref().unwrap_or_default());
        changes.tag_role_id = Set(role_id);
        self.save(changes).await?;
        let description = self.said("tagrole_on_desc", &[("role", &role)]);
        Ok(self.done("tagrole_on_title", description).await)
    }

    pub async fn rescan_tags(&self) -> Result<Embed, Failed> {
        let done = tag_role::rescan(&self.call.engine.db, self.guild_id).await?;
        let Some(done) = done else {
            let description = self.said("tagrole_not_configured_desc", &[]);
            let title = "tagrole_not_configured_title";
            return Ok(self.not_done(title, description).await);
        };
        let (added, removed) = (done.given.to_string(), done.taken.to_string());
        let values = [("added", added.as_str()), ("removed", removed.as_str())];
        let description = self.said("rescan_desc", &values);
        Ok(self.done("rescan_title", description).await)
    }
}
