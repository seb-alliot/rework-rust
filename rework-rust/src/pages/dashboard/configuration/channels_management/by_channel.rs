//! Every channel, with what the bot does in it.
use runique::prelude::*;

use crate::guild::{access::Own, channels::by_channel};
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    route_answers::read_answer,
    translated_texts::{text, text_with},
};

/// What a box can turn on, in the order of the bot (`CHANNEL_FEATURES`).
const FEATURES: [&str; 12] = [
    "autoThread",
    "logIgnored",
    "honeypot",
    "funCounting",
    "funOneWordStory",
    "funGuessNumber",
    "funWordChain",
    "funEmojiRiddle",
    "funNeverSay",
    "funEmojiOnly",
    "funImageOfDay",
    "funConfession",
];
/// What needs more than a box, thus is set in its own tab.
const PINNED: &str = "sticky";
const GENERATOR: &str = "tempVoiceGenerator";
/// How many features a folded channel names.
const NAMED: usize = 3;

/// `/channels-management/by-channel`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    channels: Vec<Channel>,
    /// Their names.
    features: HashMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Channel {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    category_name: Option<String>,
    manageable: bool,
    features: Vec<String>,
}

#[derive(Serialize)]
pub struct ByChannel {
    features: Vec<Feature>,
    channels: Vec<Row>,
}

#[derive(Serialize)]
struct Feature {
    key: String,
    label: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    icon: &'static str,
    category: Option<String>,
    named: Vec<String>,
    more: usize,
    /// The keys of its features.
    features: String,
    /// What it has that isn't a box.
    also: String,
    is_manageable: bool,
}

pub async fn load(visit: &Visit) -> Option<ByChannel> {
    let read = by_channel::read(visit.engine(), Own(visit.member.clone()));
    let Answer { channels, features } = read_answer(read).await?;
    let named = |key: &str| {
        features.get(key).cloned().unwrap_or_else(|| match key {
            PINNED => text("cm_bc_feature_sticky"),
            GENERATOR => text("cm_bc_feature_generator"),
            _ => key.to_string(),
        })
    };
    let mut keys: Vec<&String> = features.keys().collect();
    // One the page doesn't know yet goes last.
    keys.sort_by_key(|key| {
        let place = FEATURES.iter().position(|each| each == key);
        (place.unwrap_or(FEATURES.len()), *key)
    });
    Some(ByChannel {
        features: keys
            .into_iter()
            .map(|key| Feature {
                key: key.clone(),
                label: named(key),
            })
            .collect(),
        channels: channels
            .into_iter()
            .map(|channel| Row {
                icon: match channel.kind.as_str() {
                    "voice" => "volume-2",
                    "forum" => "message-square",
                    _ => "hash",
                },
                named: channel
                    .features
                    .iter()
                    .take(NAMED)
                    .map(|key| named(key))
                    .collect(),
                more: channel.features.len().saturating_sub(NAMED),
                also: also_carried(&channel.features),
                features: channel.features.join(" "),
                id: channel.id,
                name: channel.name,
                category: channel.category_name,
                is_manageable: channel.manageable,
            })
            .collect(),
    })
}

fn also_carried(features: &[String]) -> String {
    let items: Vec<String> = [
        (PINNED, "cm_bc_also_sticky"),
        (GENERATOR, "cm_bc_also_generator"),
    ]
    .into_iter()
    .filter(|(key, _)| features.iter().any(|feature| feature == key))
    .map(|(_, name)| text(name))
    .collect();
    if items.is_empty() {
        String::new()
    } else {
        text_with("cm_bc_also_carries", &[("items", &items.join(", "))])
    }
}
