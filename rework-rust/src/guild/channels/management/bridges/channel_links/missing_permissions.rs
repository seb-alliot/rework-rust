//! What the bot lacks in a channel to relay everything.
use runique::prelude::*;

use base_discord::{
    rights::{
        bot_rights::BotRights,
        permissions::{
            ATTACH_FILES, CREATE_PUBLIC_THREADS, EMBED_LINKS, MANAGE_MESSAGES, MANAGE_WEBHOOKS,
            SEND_MESSAGES, SEND_MESSAGES_IN_THREADS, USE_EXTERNAL_EMOJIS, USE_EXTERNAL_STICKERS,
            VIEW_CHANNEL,
        },
    },
    server_content::server::{Channel, Server, kind},
};
use entities_channels::{
    channel_link_group as group, channel_link_group_member as linked,
    channel_link_group_member::ChannelLinkRelayMode,
};

type Needed = (&'static str, u128);

const TO_RELAY: [Needed; 4] = [
    ("ViewChannel", VIEW_CHANNEL),
    ("SendMessages", SEND_MESSAGES),
    ("EmbedLinks", EMBED_LINKS),
    ("AttachFiles", ATTACH_FILES),
];

const FOR_WEBHOOKS: Needed = ("ManageWebhooks", MANAGE_WEBHOOKS);

/// The emojis and stickers of another server. A webhook has no role: Discord
/// gives it what everybody may do in the channel.
const FROM_ELSEWHERE: [Needed; 2] = [
    ("UseExternalEmojis", USE_EXTERNAL_EMOJIS),
    ("UseExternalStickers", USE_EXTERNAL_STICKERS),
];

const FOR_THREADS: [Needed; 2] = [
    ("CreatePublicThreads", CREATE_PUBLIC_THREADS),
    ("SendMessagesInThreads", SEND_MESSAGES_IN_THREADS),
];

const FOR_PINS: Needed = ("ManageMessages", MANAGE_MESSAGES);

/// A server of a bridge as Discord shows it, and what the bot may do there.
pub type Seen = (Arc<Option<Server>>, Option<BotRights>);

/// What a channel lacks to relay everything, named as Discord does.
#[derive(Default)]
pub struct Lacks {
    pub bot: Vec<&'static str>,
    pub everyone: Vec<&'static str>,
    /// Itself: the bot doesn't find it.
    pub channel: bool,
}

impl Lacks {
    pub fn is_nothing(&self) -> bool {
        !self.channel && self.bot.is_empty() && self.everyone.is_empty()
    }
}

/// Whether messages are written in the channel.
fn takes_messages(channel: &Channel) -> bool {
    channel.is_thread()
        || matches!(
            channel.kind,
            kind::TEXT | kind::ANNOUNCEMENT | kind::VOICE | kind::STAGE
        )
}

// Bot: channelLinkService.ts, `inspectRelayPermissions`.
pub fn lacks(group: &group::Model, member: &linked::Model, seen: Option<&Seen>) -> Lacks {
    // A server the bot doesn't see isn't said to miss anything.
    let Some((server, rights)) = seen else {
        return Lacks::default();
    };
    let Some(server) = (**server).as_ref() else {
        return Lacks::default();
    };
    let channel_id = member.channel_id.as_str();
    if !server.channel(channel_id).is_some_and(takes_messages) {
        return Lacks {
            channel: true,
            ..Default::default()
        };
    }

    let by_webhook = member.relay_mode == ChannelLinkRelayMode::Webhook;
    let mut needed = TO_RELAY.to_vec();
    if by_webhook {
        needed.push(FOR_WEBHOOKS);
    } else {
        needed.extend(FROM_ELSEWHERE);
    }
    if group.relay_threads {
        needed.extend(FOR_THREADS);
    }
    if group.relay_pins {
        needed.push(FOR_PINS);
    }
    let bot = rights
        .as_ref()
        .map(|rights| rights.lacks_in(server, channel_id, &needed));
    // A thread follows the channel it was opened in.
    let around = server.channel(server.channel_around(channel_id));
    let everyone = FROM_ELSEWHERE
        .iter()
        .filter(|_| by_webhook)
        .filter(|(_, permission)| {
            around.is_some_and(|channel| !server.everyone_may(channel, *permission))
        })
        .map(|(name, _)| *name)
        .collect();
    Lacks {
        bot: bot.unwrap_or_default(),
        everyone,
        channel: false,
    }
}
