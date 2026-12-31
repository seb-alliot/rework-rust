//! The channels of the staff, seen by nobody else.
use runique::prelude::*;

use super::{Laying, making::Wanted};
use base_web::response::Failure;
use entities_servers::guild;

impl Laying<'_> {
    pub(super) async fn make_staff_channels(&mut self) -> Result<(), Failure> {
        if !self.has("staff.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        let rules = Some(self.rules().staff_only());
        let parent_id = self.category("staff.category", None, rules).await?;
        // Without rules of their own, they get those of the category.
        let wanted = || Wanted {
            parent_id: Some(parent_id.clone()),
            ..Wanted::default()
        };

        if self.has("staff.general") {
            let chosen = self.settings.staff_announcement_channel_id.clone();
            let kept = self.channel("staff.general", chosen, wanted()).await?;
            let changes = guild::ActiveModel {
                staff_announcement_channel_id: Set(Some(kept.channel.id)),
                ..Default::default()
            };
            self.save(changes).await?;
        }
        if self.has("staff.log") {
            let chosen = self.settings.log_channel_id.clone();
            let kept = self.channel("staff.log", chosen, wanted()).await?;
            let id = Some(kept.channel.id);
            self.settings.log_channel_id.clone_from(&id);
            let changes = guild::ActiveModel {
                log_channel_id: Set(id),
                ..Default::default()
            };
            self.save(changes).await?;
        }
        Ok(())
    }
}
