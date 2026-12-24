//! Every channel, with what the bot does in it.
use runique::prelude::*;

use guild_channels::management::by_channel;
use guild_core::access::Own;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    page::member_visit::Visit,
    writing::translated_texts::{text, text_with},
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
/// In the place of the id of a channel.
const BLANK: &str = "CHANNEL";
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
    channels: Vec<Row>,
    /// Those of the channel `by_channel.js` puts them in: `CHANNEL` is its id.
    blank: Settings,
}

/// What can be changed in a channel.
#[derive(Serialize)]
struct Settings {
    id: String,
    name: String,
    boxes: Vec<FeatureBox>,
    also: String,
    is_manageable: bool,
    /// `{name}` stays in those of `blank`.
    rename_label: String,
    delete_question: String,
}

#[derive(Serialize)]
struct FeatureBox {
    key: String,
    label: String,
    is_on: bool,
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
    /// Only for the one that is opened.
    settings: Option<Settings>,
}

/// `opened`: the channel whose settings are shown at once.
pub async fn load(visit: &Visit, opened: Option<&str>) -> Option<ByChannel> {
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
    let boxes = |used: &[String]| -> Vec<FeatureBox> {
        keys.iter()
            .map(|key| FeatureBox {
                key: (*key).clone(),
                label: named(key),
                is_on: used.contains(key),
            })
            .collect()
    };
    Some(ByChannel {
        blank: Settings::of(BLANK, "{name}", boxes(&[]), String::new(), true),
        channels: channels
            .into_iter()
            .map(|channel| Row {
                settings: (opened == Some(channel.id.as_str())).then(|| {
                    Settings::of(
                        &channel.id,
                        &channel.name,
                        boxes(&channel.features),
                        other_features_text(&channel.features),
                        channel.manageable,
                    )
                }),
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
                also: other_features_text(&channel.features),
                features: channel.features.join(" "),
                id: channel.id,
                name: channel.name,
                category: channel.category_name,
                is_manageable: channel.manageable,
            })
            .collect(),
    })
}

impl Settings {
    fn of(id: &str, name: &str, boxes: Vec<FeatureBox>, also: String, is_manageable: bool) -> Self {
        let values = [("name", name)];
        Self {
            id: id.to_string(),
            name: name.to_string(),
            boxes,
            also,
            is_manageable,
            rename_label: text_with("cm_bc_rename_prompt", &values),
            delete_question: format!(
                "{}\n{}",
                text_with("cm_bc_delete_confirm_title", &values),
                text("cm_bc_delete_confirm_desc"),
            ),
        }
    }
}

fn other_features_text(features: &[String]) -> String {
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
