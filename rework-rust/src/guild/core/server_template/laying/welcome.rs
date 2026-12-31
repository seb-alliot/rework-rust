//! Where the newcomers are welcomed, and the rules they read first.
use runique::{prelude::*, translation::tf};

use super::{Laying, is_community, making::Wanted};
use crate::told;
use base_database::db::create_or_change;
use base_discord::server_content::{
    channels::Found,
    server,
    server_settings::{self, ServerSettings},
};
use base_web::response::Failure;
use entities_servers::{guild, welcome_config};
use guild_welcome::messages::settings_of;

impl Laying<'_> {
    pub(super) async fn make_welcome(&mut self) -> Result<(), Failure> {
        if !self.has("welcome.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        // A newcomer reads them before the captcha.
        let rules = self
            .rules()
            .seen_by_members(self.unverified_role.as_deref());
        let parent_id = self.category("welcome.category", None, rules).await?;
        if self.has("welcome.welcome") {
            self.make_welcome_channel(&parent_id).await?;
        }
        if self.has("welcome.rules") {
            self.make_rules_channel(&parent_id).await?;
        }
        Ok(())
    }

    async fn make_welcome_channel(&mut self, parent_id: &str) -> Result<(), Failure> {
        let settings = settings_of(&self.engine.db, self.guild_id()).await?;
        let wanted = Wanted {
            parent_id: Some(parent_id.to_string()),
            rules: Some(
                self.rules()
                    .read_by_members(self.unverified_role.as_deref()),
            ),
            ..Wanted::default()
        };
        let chosen = settings.welcome_channel_id;
        let kept = self.channel("welcome.welcome", chosen, wanted).await?;
        let row = welcome_config::ActiveModel {
            guild_id: Set(self.guild_id().to_string()),
            welcome_channel_id: Set(Some(kept.channel.id)),
            welcome_enabled: Set(true),
            ..Default::default()
        };
        let key = [welcome_config::Column::GuildId];
        create_or_change(&self.engine.db, row, &key).await?;
        Ok(())
    }

    /// The rules themselves aren't posted: nobody has written them yet.
    async fn make_rules_channel(&mut self, parent_id: &str) -> Result<(), Failure> {
        let server = server::server(self.guild_id()).await?;
        // A community has one already: Discord asks for it.
        let of_discord = (*server)
            .as_ref()
            .and_then(|server| server.protection.rules_channel_id.clone());
        let ours = self.settings.regulation_channel_id.clone();
        let chosen = ours.or_else(|| of_discord.clone());
        let wanted = Wanted {
            parent_id: Some(parent_id.to_string()),
            rules: Some(self.rules().read_by_everyone()),
            ..Wanted::default()
        };
        let kept = self.channel("welcome.rules", chosen, wanted).await?;
        if !kept.created {
            self.silence(&kept.channel).await;
        }
        let changes = guild::ActiveModel {
            regulation_channel_id: Set(Some(kept.channel.id.clone())),
            ..Default::default()
        };
        self.save(changes).await?;

        match of_discord {
            Some(id) if id == kept.channel.id => {}
            Some(_) => {
                let key = "api.server_template_warn_other_rules";
                self.laid.warnings.push(tf(key, &[&kept.channel.name]));
            }
            // Discord has this setting for communities only.
            None if (*server).as_ref().is_some_and(is_community) => {
                self.tell_discord_the_rules(kept.channel).await;
            }
            None => {}
        }
        Ok(())
    }

    /// Takes another permission, to manage the server: without it the channel stays.
    async fn tell_discord_the_rules(&mut self, channel: Found) {
        let settings = ServerSettings {
            rules_channel_id: Some(channel.id),
            ..ServerSettings::default()
        };
        let reason = &self.asked.reason;
        if let Err(error) = server_settings::edit(self.guild_id(), &settings, reason).await {
            let key = "api.server_template_warn_discord_rules";
            let warning = tf(key, &[told(error.into())]);
            self.laid.warnings.push(warning);
        }
    }
}
