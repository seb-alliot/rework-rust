//! The kinds of logs, by family: whether they are written, and where. What
//! `components/logs/type_settings.html` shows.
use runique::prelude::*;

use super::{
    address_of,
    event_catalog::{FAMILIES, label_of},
    saved::Saved,
    server_channels::ChannelGroup,
};
use base_writing::sent_values::Filled;
use dashboard_frame::visit::member_visit::Visit;
use guild_discord_logs::{self as discord_logs, formulaires::is_usually_published};
use tools::{
    answers::route_answers::read_answer,
    writing::translated_texts::{text, text_with},
};

/// `/logs/event-configs`, as our route answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    configs: Vec<Config>,
    /// The channels the modules chose on their own: they go first.
    #[serde(default)]
    module_channels: HashMap<String, Option<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    event_type: String,
    enabled: bool,
    channel_id: Option<String>,
}

#[derive(Serialize)]
pub struct Types {
    address: String,
    test_address: String,
    channels: Vec<ChannelGroup>,
    total: usize,
    families: Vec<Family>,
}

#[derive(Serialize)]
struct Family {
    label: String,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    #[serde(rename = "type")]
    kind: &'static str,
    label: String,
    /// What the search reads.
    words: String,
    is_on: bool,
    channel: Option<String>,
    inherited: Option<String>,
    module_channel: Option<String>,
    channel_label: String,
    test_label: String,
    switch_label: String,
}

impl Types {
    /// `None` when they can't be read: drawn all the same, the form would write the
    /// usual settings over the saved ones.
    pub async fn ask(visit: &Visit, saved: &Saved) -> Option<Self> {
        let answer = discord_logs::read(visit.engine(), visit.member.clone());
        let answer = read_answer::<Answer>(answer).await?;
        let own = answer.configs.iter().filter_map(Config::channel);
        let families = FAMILIES.into_iter().map(|(family, kinds)| {
            let label = text(&format!("lg_cat_{family}"));
            let inherited = saved.channel_of(family).map(|id| saved.server.label(id));
            let kinds = kinds.iter().copied();
            Family {
                rows: kinds
                    .map(|kind| Row::of(kind, &label, inherited.clone(), &answer, saved))
                    .collect(),
                label,
            }
        });
        Some(Self {
            address: address_of(visit.guild_id(), "types"),
            test_address: address_of(visit.guild_id(), "types/test"),
            channels: saved.server.writable(own),
            total: FAMILIES.iter().map(|(_, kinds)| kinds.len()).sum(),
            families: families.collect(),
        })
    }
}

impl Config {
    fn channel(&self) -> Option<&str> {
        self.channel_id.filled()
    }
}

impl Row {
    fn of(
        kind: &'static str,
        family: &str,
        inherited: Option<String>,
        answer: &Answer,
        saved: &Saved,
    ) -> Self {
        let mut configs = answer.configs.iter();
        let config = configs.find(|config| config.event_type == kind);
        let of_module = answer.module_channels.get(kind).and_then(Option::as_deref);
        let of_module = of_module.filter(|id| !id.is_empty());
        let name = label_of(kind);
        let label = text(&name);
        let description = text(&format!("{name}_d"));
        let about = [("event", label.as_str())];
        Self {
            kind,
            words: format!("{label} {description} {family} {kind}"),
            is_on: config.map_or_else(|| is_usually_published(kind), |config| config.enabled),
            channel: config.and_then(Config::channel).map(str::to_string),
            inherited,
            module_channel: of_module.map(|id| saved.server.label(id)),
            channel_label: text_with("lgs_row_channel_for", &about),
            test_label: text_with("lg_test_label", &about),
            switch_label: text_with("lgs_row_toggle", &about),
            label,
        }
    }
}
