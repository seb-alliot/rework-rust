//! What the answers say of a bridge.
use runique::{prelude::*, translation::Lang};

use base_discord::server_content::server::Server;
use discord_shared::language::{said, said_with};
use entities_channels::{
    channel_link_group_member as linked,
    channel_link_group_member::{ChannelLinkMemberMode, ChannelLinkRelayMode},
};
use guild_channels::bridges::channel_links::{Seen, bridge::Bridge, lacks, servers_of};

/// The servers of the bridges, to name their channels.
pub struct Servers<'a> {
    seen: HashMap<String, Seen>,
    /// The one the command is used on.
    here: &'a str,
    lang: Lang,
}

/// The permissions a channel may lack, by the name Discord gives them.
const PERMISSIONS: [(&str, &str); 10] = [
    ("ViewChannel", "view_channel"),
    ("SendMessages", "send_messages"),
    ("EmbedLinks", "embed_links"),
    ("AttachFiles", "attach_files"),
    ("ManageWebhooks", "manage_webhooks"),
    ("UseExternalEmojis", "external_emojis"),
    ("UseExternalStickers", "external_stickers"),
    ("CreatePublicThreads", "public_threads"),
    ("SendMessagesInThreads", "thread_messages"),
    ("ManageMessages", "manage_messages"),
];

fn permission_names(lang: Lang, permissions: &[&str]) -> String {
    let named = permissions.iter().map(|permission| {
        let known = PERMISSIONS.iter().find(|(name, _)| name == permission);
        known.map_or_else(
            || (*permission).to_string(),
            |(_, text)| said(lang, &format!("y6_clink_perm_{text}")),
        )
    });
    named.collect::<Vec<_>>().join(", ")
}

pub fn mode_name(lang: Lang, mode: &ChannelLinkMemberMode) -> String {
    let text = match mode {
        ChannelLinkMemberMode::Both => "lnk_choice_both",
        ChannelLinkMemberMode::SendOnly => "lnk_choice_send_only",
        ChannelLinkMemberMode::ReceiveOnly => "lnk_choice_receive_only",
    };
    said(lang, text)
}

pub fn relay_mode_name(lang: Lang, mode: &ChannelLinkRelayMode) -> String {
    match mode {
        ChannelLinkRelayMode::Webhook => said(lang, "lnk_mode_webhook_mirror"),
        ChannelLinkRelayMode::Embed => "Embed".to_string(),
    }
}

impl<'a> Servers<'a> {
    pub async fn of(bridges: &[Bridge], here: &'a str, lang: Lang) -> Self {
        let members = bridges.iter().flat_map(|bridge| &bridge.members);
        Self {
            seen: servers_of(members).await,
            here,
            lang,
        }
    }

    fn server(&self, guild_id: &str) -> Option<&Server> {
        (*self.seen.get(guild_id)?.0).as_ref()
    }

    /// The channel, and the server it is on when it is another one.
    fn named<'b>(&'b self, member: &'b linked::Model) -> (String, Option<&'b str>) {
        let (guild_id, channel_id) = (member.guild_id.as_str(), member.channel_id.as_str());
        if guild_id == self.here {
            return (format!("<#{channel_id}>"), None);
        }
        let server = self.server(guild_id);
        let channel = server.and_then(|server| server.channel(channel_id));
        let channel = channel.map_or(channel_id, |channel| &channel.name);
        let server = server.map_or(guild_id, |server| &server.name);
        (format!("#{channel}"), Some(server))
    }

    /// The channels of the bridge, a line each.
    pub fn members(&self, bridge: &Bridge) -> String {
        let lines = bridge.members.iter().map(|member| {
            let way = match member.mode {
                ChannelLinkMemberMode::SendOnly => "→",
                ChannelLinkMemberMode::ReceiveOnly => "←",
                ChannelLinkMemberMode::Both => "↔️",
            };
            let (channel, server) = self.named(member);
            let server = server.map_or_else(
                || said(self.lang, "lnk_this_server"),
                |name| format!("**{name}**"),
            );
            let paused = if member.enabled {
                String::new()
            } else {
                said(self.lang, "lnk_paused")
            };
            format!("{way} {channel} - {server}{paused}")
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    /// What the channels lack to relay everything, empty when they lack nothing: an emoji
    /// of elsewhere left as its name has no other explanation in sight.
    pub fn lacking(&self, bridge: &Bridge) -> String {
        let lang = self.lang;
        let mut lines = Vec::new();
        for member in &bridge.members {
            let lacking = lacks(&bridge.group, member, self.seen.get(&member.guild_id));
            if lacking.is_nothing() {
                continue;
            }
            let (channel, server) = self.named(member);
            let channel = server.map_or(channel.clone(), |name| format!("{channel} ({name})"));
            if lacking.channel {
                let values = [("channel", channel.as_str())];
                lines.push(said_with(lang, "lnk_perm_channel_missing", &values));
                continue;
            }
            let parts = [
                ("lnk_perm_bot", &lacking.bot),
                ("lnk_perm_everyone", &lacking.everyone),
            ];
            let parts: Vec<String> = parts
                .into_iter()
                .filter(|(_, permissions)| !permissions.is_empty())
                .map(|(text, permissions)| {
                    let names = permission_names(lang, permissions);
                    said_with(lang, text, &[("perms", &names)])
                })
                .collect();
            let values = [("channel", channel.as_str()), ("parts", &parts.join(" ; "))];
            lines.push(said_with(lang, "lnk_perm_missing", &values));
        }
        if lines.is_empty() {
            return String::new();
        }
        let title = said(lang, "lnk_perm_title");
        format!("\n\n{title}\n{}", lines.join("\n"))
    }
}
