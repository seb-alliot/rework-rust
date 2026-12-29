//! The voice channels, and the one that gives each member theirs.
use runique::prelude::*;

use super::{Laying, making::Wanted};
use base_web::response::Failure;
use entities_servers::guild;

impl Laying<'_> {
    pub(super) async fn make_voice_channels(&mut self) -> Result<(), Failure> {
        if !self.has("voice.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        // The channel that makes the others lives where they are made.
        let known = self.known.get("voice.category").cloned();
        let chosen = known.or_else(|| self.settings.temp_voice_category_id.clone());
        let rules = self.rules().seen_by_members(None);
        let parent_id = self.category("voice.category", chosen, rules).await?;
        let rules = self.rules().members_speak();
        let wanted = || Wanted {
            parent_id: Some(parent_id.clone()),
            rules: rules.clone(),
            ..Wanted::default()
        };

        if self.has("voice.general") {
            self.channel("voice.general", None, wanted()).await?;
        }
        if self.has("voice.generator") {
            let chosen = self.settings.temp_voice_channel_id.clone();
            let kept = self.channel("voice.generator", chosen, wanted()).await?;
            let name = self.asked.lang.get("bot.setup_template_voice_name");
            let changes = guild::ActiveModel {
                temp_voice_enabled: Set(true),
                temp_voice_channel_id: Set(Some(kept.channel.id)),
                temp_voice_category_id: Set(Some(parent_id.clone())),
                // The one the staff chose for a channel already there stays.
                temp_voice_name_template: if kept.created {
                    Set(name.into_owned())
                } else {
                    NotSet
                },
                ..Default::default()
            };
            self.save(changes).await?;
        }
        Ok(())
    }
}
