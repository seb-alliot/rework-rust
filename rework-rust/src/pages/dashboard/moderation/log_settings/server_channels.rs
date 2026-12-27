//! The channels of the server, grouped as Discord does: the groups
//! `components/forms/channel_select.html` takes.
use runique::prelude::{serde_json::Value, *};

use base_discord::server_content::{channel_lists, server};
use dashboard_frame::visit::member_visit::Visit;
use tools::{forms::form_choices::with_sign, writing::translated_texts::text};

const VOICE: &str = "voice";

/// None of them when Discord doesn't answer.
#[derive(Default)]
pub struct ServerChannels {
    /// Those the bot may write in, the chats of the voice ones too.
    written: Vec<Channel>,
    voice: Vec<Channel>,
    categories: Vec<Channel>,
}

struct Channel {
    id: String,
    name: String,
    parent: Option<String>,
    is_voice: bool,
    /// With the sign of its kind before its name.
    shown: String,
}

#[derive(Serialize)]
pub struct ChannelGroup {
    title: String,
    channels: Vec<ShownChannel>,
}

#[derive(Serialize)]
struct ShownChannel {
    id: String,
    name: String,
    shown: String,
    glyph: &'static str,
    hint: Option<String>,
    disabled: bool,
}

impl Channel {
    fn of(channel: &Value) -> Self {
        let said = |key: &str| channel[key].as_str().map(str::to_string);
        Self {
            id: said("id").unwrap_or_default(),
            name: said("name").unwrap_or_default(),
            parent: said("parentId"),
            is_voice: channel["type"].as_str() == Some(VOICE),
            shown: with_sign(channel).name,
        }
    }

    fn shown(&self) -> ShownChannel {
        ShownChannel {
            id: self.id.clone(),
            name: self.name.clone(),
            shown: self.shown.clone(),
            glyph: if self.is_voice { "" } else { "#" },
            hint: None,
            disabled: false,
        }
    }
}

impl ServerChannels {
    pub async fn ask(visit: &Visit) -> Self {
        let Ok(server) = server::server(visit.guild_id()).await else {
            return Self::default();
        };
        let Some(server) = server.as_ref() else {
            return Self::default();
        };
        let voice = channel_lists::voice(server).into_iter().map(|mut channel| {
            channel["type"] = VOICE.into();
            Channel::of(&channel)
        });
        let named = |channels: Vec<Value>| channels.iter().map(Channel::of).collect();
        Self {
            written: named(channel_lists::writable(server)),
            voice: voice.collect(),
            categories: named(channel_lists::categories(server)),
        }
    }

    /// `#name`; `None` for a channel that is no more.
    pub fn name(&self, id: &str) -> Option<String> {
        let channel = self.written.iter().find(|channel| channel.id == id)?;
        Some(format!("#{}", channel.name))
    }

    /// The same, said to be unknown.
    pub fn label(&self, id: &str) -> String {
        self.name(id).unwrap_or_else(|| text("lg_unknown_channel"))
    }

    /// The channels the logs may go to. The `saved` ones that are no more stay: a
    /// form would otherwise erase them.
    pub fn writable<'a>(&self, saved: impl IntoIterator<Item = &'a str>) -> Vec<ChannelGroup> {
        let voice = self.written.iter().filter(|channel| channel.is_voice);
        self.groups(voice.collect(), saved)
    }

    /// The same, with every voice channel.
    pub fn all<'a>(&self, saved: impl IntoIterator<Item = &'a str>) -> Vec<ChannelGroup> {
        self.groups(self.voice.iter().collect(), saved)
    }

    /// The categories in their order, the channels out of any, then the voice ones.
    fn groups<'a>(
        &self,
        voice: Vec<&Channel>,
        saved: impl IntoIterator<Item = &'a str>,
    ) -> Vec<ChannelGroup> {
        let mut gone: Vec<&str> = Vec::new();
        for id in saved {
            let mut known = self.written.iter().chain(voice.iter().copied());
            if !known.any(|channel| channel.id == id) && !gone.contains(&id) {
                gone.push(id);
            }
        }
        let texts: Vec<&Channel> = self
            .written
            .iter()
            .filter(|channel| !channel.is_voice)
            .collect();
        let mut groups: Vec<ChannelGroup> = self
            .categories
            .iter()
            .map(|category| ChannelGroup {
                title: category.name.clone(),
                channels: texts
                    .iter()
                    .filter(|channel| channel.parent.as_ref() == Some(&category.id))
                    .map(|channel| channel.shown())
                    .collect(),
            })
            .collect();
        let is_grouped = groups.iter().any(|group| !group.channels.is_empty());
        let is_loose = |channel: &Channel| {
            let mut categories = self.categories.iter();
            !categories.any(|category| channel.parent.as_ref() == Some(&category.id))
        };
        let loose = texts.iter().filter(|channel| is_loose(channel));
        let unknown = gone.into_iter().map(|id| ShownChannel {
            id: id.to_string(),
            name: text("lg_unknown_channel"),
            shown: text("lg_unknown_channel"),
            glyph: "",
            hint: None,
            disabled: false,
        });
        groups.push(ChannelGroup {
            title: if is_grouped {
                text("lgs_ch_uncategorized")
            } else {
                String::new()
            },
            channels: loose
                .map(|channel| channel.shown())
                .chain(unknown)
                .collect(),
        });
        groups.push(ChannelGroup {
            title: text("lgs_ch_voice"),
            channels: voice.into_iter().map(Channel::shown).collect(),
        });
        groups.retain(|group| !group.channels.is_empty());
        groups
    }
}
