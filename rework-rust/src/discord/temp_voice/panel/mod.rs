//! The public panel of a channel: a message that says its state, and what everyone may
//! click.
pub mod buttons;
pub mod card;
pub mod icons;
pub mod menus;
pub mod people;
mod picture;
pub mod posting;
pub mod refresh;
mod rows;
pub mod state;

use runique::prelude::tracing;

use base_discord::requests::{
    attached_files::AttachedFile,
    messages::{Embed, Mentions, Message, components::Component},
};
use guild_temp_voice::{
    open::TempChannel,
    presentation::{Components, PanelMode, Presentation},
    requests::RequestSettings,
    settings::{ModuleSettings, OwnerMention},
};

use self::{icons::Icons, people::people_in, state::State};
use crate::{around::Around, channel::OnDiscord};

/// How all the buttons and the menus of the module are named, then what they do.
pub const PREFIX: &str = "tempvoice:";

/// Where the panel is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Written {
    New,
    /// Over the message already there.
    Over,
}

struct Panel {
    embed: Embed,
    rows: Vec<Component>,
    picture: Option<AttachedFile>,
    components: Components,
    mention: OwnerMention,
    owner_id: String,
}

impl Panel {
    /// The panel as the channel is now. Not within its turn: a picture takes time.
    async fn of(
        around: &Around,
        settings: &ModuleSettings,
        channel: &OnDiscord,
        open: &TempChannel,
    ) -> Self {
        let (lang, guild_id) = (around.lang, around.guild_id.as_str());
        let state = State::read(around, channel, open).await;
        let requests = RequestSettings::read(around.db(), guild_id).await;
        let generator_id = open.generator_id.as_deref();
        let looks = Presentation::in_channel(settings, &around.generators, generator_id);
        let icons = Icons::read().await;

        let rows = match looks.mode {
            PanelMode::Classic => rows::doors(&state, &requests, &icons, lang),
            PanelMode::Flat => {
                let present = people_in(guild_id, &channel.id).await;
                rows::flat(&state, &requests, &present, &icons, lang)
            }
        };
        let (embed, picture) = if looks.is_laid_out_by_discord() {
            (card::with_fields(&state, &icons, lang), None)
        } else {
            match picture::drawn(around, &channel.id, &state, &looks, &icons).await {
                Ok((embed, file)) => (embed, Some(file)),
                // Never a channel without a panel for want of a picture.
                Err(why) => {
                    let channel_id = &channel.id;
                    tracing::warn!(
                        why,
                        channel_id,
                        "carte d’état non rendue en image, repli sur le texte"
                    );
                    (card::with_fields(&state, &icons, lang), None)
                }
            }
        };
        Self {
            embed,
            rows,
            picture,
            components: looks.components,
            mention: settings.owner_mention,
            owner_id: state.owner_id,
        }
    }

    /// The message, its owner mentioned where the server wants. `keeps_embeds` for one that
    /// isn't to become containers.
    fn into_message(self, written: Written, keeps_embeds: bool) -> Message {
        let mut embed = self.embed;
        let mut content = None;
        let mentions = match self.mention {
            OwnerMention::InPanel => {
                // Discord notifies nobody from an embed.
                if self.components == Components::Embed {
                    content = embed.description.take();
                }
                Mentions::of_member(&self.owner_id)
            }
            OwnerMention::Apart => {
                embed.description = None;
                Mentions::Closed
            }
            OwnerMention::Nowhere => Mentions::Closed,
        };
        let is_over = written == Written::Over;
        // What isn't said stays: a former line, a former picture.
        if is_over && keeps_embeds {
            content.get_or_insert_default();
        }
        Message {
            content,
            embeds: vec![embed],
            components: Some(self.rows),
            mentions,
            files: self.picture.into_iter().collect(),
            kept_files: is_over.then(Vec::new),
            keeps_embeds,
            ..Message::default()
        }
    }
}
