//! Where the members talk, play, and read what the bot highlights.
use runique::prelude::*;

use super::{Laying, making::Wanted};
use base_database::db::{create_or_change, read_column};
use base_web::response::Failure;
use entities_progression::{level_config, starboard_config};
use entities_servers::guild;
use guild_channels::threads::auto_threads::turn_in_channel;

/// What the settings of the levels hold instead of a channel: they are told in private.
const IN_PRIVATE: &str = "DM";

impl Laying<'_> {
    /// A channel in the category `parent_id` where the members talk.
    async fn open_channel(
        &mut self,
        key: &'static str,
        chosen: Option<String>,
        parent_id: &str,
    ) -> Result<String, Failure> {
        let wanted = Wanted {
            parent_id: Some(parent_id.to_string()),
            rules: self.rules().members_talk(),
            ..Wanted::default()
        };
        Ok(self.channel(key, chosen, wanted).await?.channel.id)
    }

    /// One the members read, and where they react.
    async fn read_only_channel(
        &mut self,
        key: &'static str,
        chosen: Option<String>,
        parent_id: &str,
    ) -> Result<String, Failure> {
        let wanted = Wanted {
            parent_id: Some(parent_id.to_string()),
            rules: Some(self.rules().read_by_members(None)),
            ..Wanted::default()
        };
        Ok(self.channel(key, chosen, wanted).await?.channel.id)
    }

    pub(super) async fn make_fun_channels(&mut self) -> Result<(), Failure> {
        if !self.has("fun.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        let rules = self.rules().seen_by_members(None);
        let parent_id = self.category("fun.category", None, rules).await?;
        for key in ["fun.memes", "fun.games", "fun.music"] {
            if self.has(key) {
                self.open_channel(key, None, &parent_id).await?;
            }
        }
        if self.has("fun.starboard") {
            let chosen: Option<Option<String>> = read_column::<starboard_config::Entity, _>(
                &self.engine.db,
                starboard_config::Column::ChannelId,
                (starboard_config::Column::GuildId, self.guild_id()),
            )
            .await?;
            let chosen = chosen.flatten();
            let id = self
                .read_only_channel("fun.starboard", chosen.clone(), &parent_id)
                .await?;
            if chosen.as_ref() != Some(&id) {
                let row = starboard_config::ActiveModel {
                    guild_id: Set(self.guild_id().to_string()),
                    enabled: Set(true),
                    channel_id: Set(Some(id)),
                    ..Default::default()
                };
                let key = [starboard_config::Column::GuildId];
                create_or_change(&self.engine.db, row, &key).await?;
            }
        }
        Ok(())
    }

    pub(super) async fn make_text_channels(&mut self) -> Result<(), Failure> {
        if !self.has("text.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        let rules = self.rules().seen_by_members(None);
        let parent_id = self.category("text.category", None, rules).await?;
        for key in ["text.general", "text.media", "text.random"] {
            if !self.has(key) {
                continue;
            }
            let id = self.open_channel(key, None, &parent_id).await?;
            if key == "text.media" && self.has("module.auto_thread") {
                self.open_threads_in(&id).await?;
            }
        }
        Ok(())
    }

    /// A thread for each picture. The channels that already have theirs keep them.
    async fn open_threads_in(&self, channel_id: &str) -> Result<(), Failure> {
        let mut known = self.settings.auto_thread_channels.iter().flatten();
        if !known.any(|id| id == channel_id) {
            turn_in_channel(self.engine, self.guild_id(), channel_id, true).await?;
        }
        let changes = guild::ActiveModel {
            auto_thread_enabled: Set(true),
            ..Default::default()
        };
        Ok(self.save(changes).await?)
    }

    pub(super) async fn make_bot_channels(&mut self) -> Result<(), Failure> {
        if !self.has("bots.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        let rules = self.rules().seen_by_members(None);
        let parent_id = self.category("bots.category", None, rules).await?;
        if self.has("bots.rpg") {
            let chosen = self.settings.economy_channel_id.clone();
            let id = self.open_channel("bots.rpg", chosen, &parent_id).await?;
            let changes = guild::ActiveModel {
                economy_channel_id: Set(Some(id)),
                ..Default::default()
            };
            self.save(changes).await?;
        }
        if self.has("bots.level") {
            self.make_level_channel(&parent_id).await?;
        }
        Ok(())
    }

    async fn make_level_channel(&mut self, parent_id: &str) -> Result<(), Failure> {
        let guild_id = self.guild_id();
        let settings = search!(level_config::Entity => GuildId eq guild_id)
            .first(&self.engine.db)
            .await?;
        let (chosen, message) = settings.map_or_else(Default::default, |settings| {
            (settings.level_up_channel_id, settings.level_up_message)
        });
        let of_channel = chosen.clone().filter(|id| id != IN_PRIVATE);
        let id = self
            .read_only_channel("bots.level", of_channel, parent_id)
            .await?;
        if chosen.as_ref() == Some(&id) {
            return Ok(());
        }
        // The usual message is written down: an empty field wouldn't tell what is going to
        // be posted.
        let message = match message.trim() {
            "" => {
                let usual = "bot.leveling_levelup_default_message";
                self.asked.lang.get(usual).into_owned()
            }
            written => written.to_string(),
        };
        let row = level_config::ActiveModel {
            guild_id: Set(self.guild_id().to_string()),
            level_up_channel_id: Set(Some(id)),
            level_up_message: Set(message),
            ..Default::default()
        };
        let key = [level_config::Column::GuildId];
        create_or_change(&self.engine.db, row, &key).await?;
        Ok(())
    }
}
