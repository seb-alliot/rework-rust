//! The raid mode, the two locks and the quarantine, turned on by hand.
use runique::{chrono::TimeDelta, translation::with_lang};

use super::{Asked, shown_date};
use crate::{failed, refused, settings};
use base_database::db::now;
use base_discord::{
    requests::messages::Embed,
    rights::{
        permissions::{MANAGE_CHANNELS, MANAGE_ROLES},
        reach::BotReach,
    },
};
use base_redis::shared_with_bot::forget_server_at_once;
use discord_shared::failures::Failed;
use guild_moderation::applied_sanctions::jail::setup::set_up;
use guild_raid_protection::emergency::{Lock, on_server};

impl Asked<'_> {
    pub async fn turn_raid_mode(&self, is_on: bool) -> Result<Embed, Failed> {
        let engine = &self.call.engine;
        let settings = settings::read(&engine.db, self.guild_id).await?;
        if settings.is_some_and(|settings| settings.raid_mode_active) == is_on {
            let title = if is_on {
                "raidmode_already"
            } else {
                "raidmode_not_active"
            };
            return Ok(self.not_done(title, String::new()).await);
        }
        let user_id = &self.call.user_id;
        let saved = on_server::turn_raid_mode(engine, self.guild_id, is_on, user_id).await?;
        if !is_on {
            return Ok(self.done("raidmode_off_title", String::new()).await);
        }
        let description = self.said("raidmode_on_desc", &[("action", &saved.anti_raid_action)]);
        Ok(self.done("raidmode_on_title", description).await)
    }

    pub async fn turn_lock(&self, lock: Lock, is_on: bool) -> Result<Embed, Failed> {
        let name = match lock {
            Lock::Arrivals => "joinlock",
            Lock::PrivateMessages => "dmlock",
        };
        // Without a number of hours, for good.
        let hours = self.call.integer("duration").filter(|hours| *hours != 0);
        let until = hours.map(|hours| now() + TimeDelta::hours(hours));
        let engine = &self.call.engine;
        let turned = on_server::turn_lock(engine, self.guild_id, lock, is_on, until).await;
        turned.map_err(failed)?;
        if !is_on {
            let title = format!("{name}_off_title");
            return Ok(self.done(&title, String::new()).await);
        }
        let what = self.said(&format!("{name}_blocked"), &[]);
        let when = match until {
            Some(until) => self.said("lock_until", &[("date", &shown_date(until, 'f'))]),
            None => self.said("lock_forever", &[]),
        };
        let title = format!("{name}_on_title");
        Ok(self.done(&title, format!("{what}{when}.")).await)
    }

    pub async fn set_jail_up(&self) -> Result<Embed, Failed> {
        let reach = BotReach::on(self.guild_id).await.map_err(refused)?;
        if !reach.has(MANAGE_ROLES | MANAGE_CHANNELS) {
            let description = self.said("jail_perms_desc", &[]);
            return Ok(self.not_done("jail_perms_title", description).await);
        }
        let engine = &self.call.engine;
        let with_channel = self.call.boolean("channel").unwrap_or(false);
        let work = set_up(&engine.db, self.guild_id, with_channel);
        let jail = with_lang(self.call.lang, work).await.map_err(failed)?;
        forget_server_at_once(engine, self.guild_id).await;

        let role = format!("<@&{}>", jail.role_id);
        let count = jail.channels_updated.to_string();
        let channel = match &jail.channel_id {
            Some(id) => self.said("jail_ready_channel", &[("channel", &format!("<#{id}>"))]),
            None => self.said("jail_ready_no_channel", &[]),
        };
        let lines = [
            self.said("jail_ready_role", &[("role", &role), ("count", &count)]),
            channel,
            self.said("jail_ready_hint", &[]),
        ];
        Ok(self.done("jail_ready_title", lines.join("\n")).await)
    }
}
