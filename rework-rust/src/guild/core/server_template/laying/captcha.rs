//! What a newcomer goes through before the member role: a category only they see.
use runique::prelude::*;

use super::{Laying, making::Wanted};
use base_database::db::create_or_change;
use base_web::response::Failure;
use entities_protection::raid_protection_config::{ActiveModel, Column};

impl Laying<'_> {
    pub(super) async fn make_captcha(&mut self) -> Result<(), Failure> {
        if !self.has("captcha.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        let rules = Some(self.rules().unverified_see());
        let parent_id = self.category("captcha.category", None, rules).await?;

        let wanted = Wanted {
            parent_id: Some(parent_id.clone()),
            rules: Some(self.rules().unverified_talk()),
            ..Wanted::default()
        };
        let chosen = self.captcha.captcha_channel_id.clone();
        let text = self.channel("captcha.text", chosen, wanted).await?;

        let wanted = Wanted {
            parent_id: Some(parent_id),
            rules: Some(self.rules().unverified_wait()),
            // The bot, and the member whose turn it is.
            user_limit: Some(2),
            ..Wanted::default()
        };
        let chosen = self.captcha.captcha_voice_channel_id.clone();
        let voice = self.channel("captcha.voice", chosen, wanted).await?;

        let settings = ActiveModel {
            guild_id: Set(self.guild_id().to_string()),
            captcha_enabled: Set(true),
            // The spoken one is for the staff to choose: it takes a queue.
            captcha_mode: Set("IMAGE".to_string()),
            captcha_channel_id: Set(Some(text.channel.id)),
            captcha_voice_channel_id: Set(Some(voice.channel.id)),
            captcha_unverified_role_id: Set(self.unverified_role.clone()),
            captcha_verified_role_id: Set(self.member_role.clone()),
            // Out of that category: newcomers have nothing to read there.
            captcha_log_channel_id: match &self.settings.log_channel_id {
                Some(id) => Set(Some(id.clone())),
                None => NotSet,
            },
            ..Default::default()
        };
        create_or_change(&self.engine.db, settings, &[Column::GuildId]).await?;
        self.turn_on("raid_protection").await
    }
}
