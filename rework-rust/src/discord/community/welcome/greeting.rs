//! The welcome message, in the layout the server chose.
use runique::{axum::body::Bytes, prelude::tracing};

use super::{kept_messages, newcomer::Newcomer, texts};
use base_bot::told::welcome::{self, Card, Counts};
use base_discord::{
    DiscordError,
    requests::{
        attached_files::AttachedFile,
        messages::{
            Embed, Mentions, Message,
            components::{Button, Component},
            post_or_why,
        },
    },
};
use entities_servers::welcome_config::Model as Settings;
use guild_welcome::link_buttons::{self, LinkButton};
use guild_welcome_experiments::Version;

const COLOR: u32 = 0x5865f2;
const CARD: &str = "welcome-card.png";

/// Greets the newcomer. What the `version` of the test under way says takes the place of
/// the settings, the rest follows them.
pub async fn greet(
    newcomer: &Newcomer,
    settings: &Settings,
    version: Option<&Version>,
    counts: Counts,
) {
    if !settings.welcome_enabled {
        return;
    }
    let Some(channel_id) = newcomer.channel(settings.welcome_channel_id.as_deref()) else {
        return;
    };
    let template = match version.and_then(|version| version.message.as_deref()) {
        Some(own) => own,
        None => {
            let others = settings.welcome_extra_messages.as_deref();
            texts::drawn(&settings.welcome_message, others.unwrap_or_default())
        }
    };
    let text = texts::filled(template, newcomer.server(), &newcomer.member, Some(counts));
    let has_card = version
        .and_then(|version| version.image_enabled)
        .unwrap_or(settings.welcome_image_enabled);
    if text.is_empty() && !has_card {
        return;
    }
    let (guild_id, user_id) = (newcomer.guild_id.as_str(), newcomer.user_id());
    let card = if has_card {
        let name = &newcomer.member.user.username;
        match welcome::card(guild_id, user_id, name, Card::Welcome).await {
            Ok(card) => Some(card),
            // As the TypeScript bot: no message without its card.
            Err(why) => {
                tracing::error!(
                    guild_id,
                    user_id,
                    why,
                    "carte d'arrivée non dessinée, membre non accueilli"
                );
                return;
            }
        }
    } else {
        None
    };

    let greeting = Greeting {
        settings,
        user_id,
        text: &text,
        card: card.map(Bytes::from),
        buttons: link_buttons::read(&settings.welcome_buttons),
    };
    let mut posted = post_or_why(channel_id, &greeting.message(true)).await;
    // An emoji deleted since has Discord refuse the whole message.
    if let Err(refusal) = &posted
        && matches!(refusal.error, DiscordError::Refused(_))
        && greeting.buttons.iter().any(|button| button.emoji.is_some())
    {
        posted = post_or_why(channel_id, &greeting.message(false)).await;
    }
    let message_id = match posted {
        Ok(message_id) => message_id,
        Err(refusal) => {
            tracing::warn!(%refusal, guild_id, user_id, channel_id, "bienvenue non envoyée");
            return;
        }
    };
    if settings.welcome_delete_on_leave {
        let db = &newcomer.engine.db;
        let kept = kept_messages::remember(db, guild_id, user_id, channel_id, &message_id).await;
        if let Err(error) = kept {
            tracing::error!(%error, guild_id, user_id, "bienvenue non retenue, elle restera au départ");
        }
    }
}

struct Greeting<'a> {
    settings: &'a Settings,
    user_id: &'a str,
    text: &'a str,
    card: Option<Bytes>,
    buttons: Vec<LinkButton>,
}

impl Greeting<'_> {
    fn message(&self, has_emojis: bool) -> Message {
        let pings = self.settings.welcome_ping_member;
        let mentions = if pings {
            Mentions::AsWritten
        } else {
            // The newcomer is named without being notified.
            Mentions::AllButMembers
        };
        let row = self.row(has_emojis);
        let text = (!self.text.is_empty()).then(|| self.text.to_string());
        let picture = self.card.as_ref().map(|_| format!("attachment://{CARD}"));
        let mut message = match self.settings.welcome_layout.as_str() {
            "V2" => {
                let parts = text
                    .map(Component::text)
                    .into_iter()
                    .chain(picture.map(|url| Component::gallery([url])))
                    .chain(row);
                Message::components(vec![Component::container(Some(COLOR), parts.collect())])
                    .notifying(mentions)
            }
            "EMBED" => {
                let embed = Embed {
                    description: text,
                    color: COLOR,
                    image: picture,
                    ..Embed::default()
                };
                Message {
                    // A name in an embed notifies nobody: the member is named outside too.
                    content: pings.then(|| format!("<@{}>", self.user_id)),
                    mentions: if pings {
                        Mentions::of_member(self.user_id)
                    } else {
                        mentions
                    },
                    ..Message::embed(embed)
                }
                .with_components(row.into_iter().collect())
            }
            _ => Message {
                content: text,
                mentions,
                ..Message::default()
            }
            .with_components(row.into_iter().collect()),
        };
        message
            .files
            .extend(self.card.clone().map(|content| AttachedFile {
                name: CARD.to_string(),
                content,
            }));
        message
    }

    fn row(&self, has_emojis: bool) -> Option<Component> {
        let buttons: Vec<Button> = self
            .buttons
            .iter()
            .map(|button| {
                let link = Button::link(&button.url, &button.label);
                match button.emoji.as_deref().filter(|_| has_emojis) {
                    Some(emoji) => link.with_emoji(emoji),
                    None => link,
                }
            })
            .collect();
        (!buttons.is_empty()).then(|| Component::buttons(buttons))
    }
}
