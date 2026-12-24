//! What the bot answers about the activity of the servers.
use runique::prelude::*;

use super::sheet_of;
use crate::{
    layout::figures::{Ranked, compact},
    servers::server_sheet::answer::Content,
};
use pages_core::dashboard::shared::writing::translated_texts::{counted, text, text_with};

/// What the bot answers: `/api/admin/insights/activity`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Fleet {
    pub(super) series: Vec<Day>,
    pub(super) totals: Totals,
    /// Monday first, by hour, in UTC.
    pub(super) heat: Option<Vec<Vec<f64>>>,
    pub(super) guilds: Vec<Server>,
    pub(super) silent_guilds: i64,
    pub(super) channels: Vec<Channel>,
    pub(super) categories: Vec<Category>,
    pub(super) content: Option<Content>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Totals {
    pub(super) messages_count: f64,
    pub(super) reactions_count: f64,
    pub(super) voice_minutes: f64,
    pub(super) members_joined: i64,
    pub(super) members_left: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) messages_count: f64,
    pub(super) reactions_count: f64,
    pub(super) voice_minutes: f64,
    pub(super) members_joined: f64,
    pub(super) members_left: f64,
    pub(super) active_guilds: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Server {
    guild_id: String,
    name: Option<String>,
    icon: Option<String>,
    member_count: f64,
    pub(super) messages: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Channel {
    guild_id: String,
    name: Option<String>,
    guild_name: Option<String>,
    pub(super) messages: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Category {
    guild_id: String,
    name: Option<String>,
    guild_name: Option<String>,
    pub(super) messages: f64,
    pub(super) channels: i64,
}

impl Server {
    /// `None` for one where nothing was written.
    pub(super) fn ranked(&self) -> Option<Ranked> {
        let name = self.name.as_ref().unwrap_or(&self.guild_id);
        let members = text_with("cns_members_count", &[("n", &compact(self.member_count))]);
        (self.messages > 0.0).then(|| {
            Ranked::new(name.clone(), self.messages)
                .sub(members)
                .image(self.icon.as_deref())
                .leading_to(sheet_of(&self.guild_id))
        })
    }
}

impl Channel {
    pub(super) fn ranked(&self) -> Ranked {
        let name = self.name.clone();
        let name = name.unwrap_or_else(|| text("cns_channel_deleted"));
        Ranked::new(format!("#{name}"), self.messages)
            .sub(self.guild_name.clone().unwrap_or_default())
            .leading_to(sheet_of(&self.guild_id))
    }
}

impl Category {
    pub(super) fn ranked(&self) -> Ranked {
        let name = self.name.clone();
        let channels = counted(self.channels, "cns_channel_one", "cns_channel_many");
        let about = match &self.guild_name {
            Some(server) => format!("{server} · {channels}"),
            None => channels,
        };
        Ranked::new(
            name.unwrap_or_else(|| text("cns_no_category")),
            self.messages,
        )
        .sub(about)
        .leading_to(sheet_of(&self.guild_id))
    }
}
