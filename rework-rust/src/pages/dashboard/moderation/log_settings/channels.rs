//! Where the logs go: the usual channel, those left out, and one for each family.
use runique::prelude::*;

use super::{
    address_of,
    saved::Saved,
    server_channels::{ChannelGroup, ServerChannels},
};
use guild_discord_logs::formulaires::FAMILIES;
use tools::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub struct Channels {
    usual_address: String,
    usual: String,
    /// `#name`, or nothing.
    usual_name: String,
    groups: Vec<ChannelGroup>,
    ignored_address: String,
    ignored: Vec<String>,
    /// The voice ones too.
    ignorable: Vec<ChannelGroup>,
    families_address: String,
    families_help: String,
    /// None when the settings can't be read.
    families: Vec<Family>,
}

#[derive(Serialize)]
struct Family {
    name: &'static str,
    label: String,
    channel_label: String,
    /// Its own channel.
    channel: String,
    /// The name of the one that applies: `log_settings.js` gives it to its kinds.
    goes_to: String,
}

impl Channels {
    pub fn of(saved: &Saved, guild_id: &str) -> Self {
        let Saved { places, server, .. } = saved;
        let usual = places.usual.clone().unwrap_or_default();
        let usual_name = server.name(&usual).unwrap_or_default();
        let of_families = FAMILIES
            .into_iter()
            .filter_map(|name| saved.own_channel_of(name));
        Self {
            usual_address: address_of(guild_id, "channel"),
            groups: server.writable(of_families.chain(places.usual.as_deref())),
            ignored_address: address_of(guild_id, "ignored"),
            ignorable: server.all(places.ignored.iter().map(String::as_str)),
            ignored: places.ignored.clone(),
            families_address: address_of(guild_id, "families"),
            families_help: if usual_name.is_empty() {
                text("lg_category_channels_desc_none")
            } else {
                text_with("lg_category_channels_desc", &[("channel", &usual_name)])
            },
            families: if saved.settings.is_some() {
                let families = FAMILIES.into_iter();
                families
                    .map(|name| Family::of(name, saved, server))
                    .collect()
            } else {
                Vec::new()
            },
            usual,
            usual_name,
        }
    }
}

impl Family {
    fn of(name: &'static str, saved: &Saved, server: &ServerChannels) -> Self {
        let label = text(&format!("lg_cat_{name}"));
        let goes_to = saved.channel_of(name).map(|id| server.label(id));
        Self {
            name,
            channel_label: text_with("lgs_family_channel_for", &[("family", &label)]),
            channel: saved.own_channel_of(name).unwrap_or_default().to_string(),
            goes_to: goes_to.unwrap_or_default(),
            label,
        }
    }
}
