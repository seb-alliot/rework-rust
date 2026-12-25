//! `POST /dashboard/{guild_id}/public-pages/wrapped`: whether the bot announces
//! the Wrapped, and in which channel.
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base::common::database::db::create_or_change;
use entities_wrapped_recaps::wrapped_announcement;

#[form(schema = wrapped_announcement, fields = [enabled, channel_id])]
pub struct WrappedAnnouncement;

const CHANNEL: &str = "channel_id";

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl WrappedAnnouncement {
    pub const NAME: &'static str = "wrapped_announcement";

    /// Gives the list its channels, as `(id, name)`: before `try_form`.
    pub fn offer(&mut self, channels: Vec<(String, String)>) {
        self.forms_mut().field_choices(CHANNEL, "", channels);
    }

    pub fn is_on(&self) -> bool {
        self.cleaned("enabled").unwrap_or_default()
    }

    /// `None` when the bot picks it.
    pub fn channel(&self) -> Option<String> {
        self.cleaned(CHANNEL)
    }

    /// Writes it for the server `guild_id`, which may have no row yet. Not
    /// `save`: a server writes its first row by its own identifier.
    pub async fn write(&self, db: &ADb, guild_id: &str) -> Result<(), DbErr> {
        let row = wrapped_announcement::ActiveModel {
            guild_id: Set(guild_id.to_string()),
            enabled: Set(self.is_on()),
            channel_id: Set(self.channel()),
            ..Default::default()
        };
        create_or_change(db, row, &[wrapped_announcement::Column::GuildId]).await?;
        Ok(())
    }
}

#[async_trait]
impl RuniqueForm for WrappedAnnouncement {
    fn customize(form: &mut Forms) {
        form.field_label("enabled", "")
            .field_required("enabled", false)
            .field_attr("enabled", "aria-label", &text("wr_announce_toggle"));
        form.field(&ChoiceField::new(CHANNEL));
        let automatic = text("wr_announce_channel_auto");
        form.field_placeholder(CHANNEL, &automatic)
            .field_attr(CHANNEL, "data-searchable-select", "")
            .field_attr(CHANNEL, "data-clearable", "")
            .field_attr(CHANNEL, "data-placeholder", &automatic)
            .field_attr(CHANNEL, "data-show-id", "false")
            .field_attr(CHANNEL, "aria-describedby", "wrapped-channel-help");
    }
}
