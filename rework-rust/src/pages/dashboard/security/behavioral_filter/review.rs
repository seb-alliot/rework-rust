//! The detections to judge: each a true or a false positive, from which the bot
//! weighs its signals again.
use std::collections::BTreeMap;

use runique::chrono::{DateTime, Utc};
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::whole_number_in;
use page_settings_cards::Config;
use tools::{
    forms::form_choices::{Choice, channel_name},
    writing::translated_texts::{ago, text, text_with},
};

/// A detection, as `/raid-protection/spam/samples` lists it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    id: String,
    user_id: String,
    channel_id: String,
    score: f64,
    #[serde(default)]
    shadow: bool,
    content_preview: Option<String>,
    label: Option<String>,
    created_at: DateTime<Utc>,
    #[serde(default)]
    features: Features,
}

#[derive(Deserialize, Default)]
struct Features {
    #[serde(default)]
    signals: BTreeMap<String, Value>,
}

/// The signals the bot names.
const SIGNAL_NAMES: [&str; 14] = [
    "no_typing",
    "paste_burst",
    "inhuman_rate",
    "regular_intervals",
    "cross_channel_burst",
    "attachment_flood",
    "near_duplicate",
    "repeat_identical",
    "mention_burst",
    "everyone_attempt",
    "unicode_obfuscation",
    "invite_link",
    "first_message_link",
    "link_from_newcomer",
];

#[derive(Serialize)]
pub struct Review {
    pending_only: bool,
    /// The decisions still needed before the weights are measured again.
    labels_needed: String,
    /// What the empty list says.
    empty: String,
    samples: Vec<ShownSample>,
}

#[derive(Serialize)]
struct ShownSample {
    id: String,
    score: String,
    /// From the threshold of the timeout.
    is_high: bool,
    user_id: String,
    channel: String,
    shadow: bool,
    /// What it was judged to be, if it was.
    judged: String,
    ago: String,
    preview: String,
    signals: Vec<Signal>,
}

#[derive(Serialize)]
struct Signal {
    name: String,
    score: String,
}

impl Review {
    pub fn of(
        samples: Vec<Sample>,
        pending_only: bool,
        labels_needed: u64,
        config: &Config,
        channels: &[Choice],
    ) -> Self {
        let samples = samples
            .into_iter()
            .map(|sample| {
                let is_high = sample.score >= whole_number_in(config, "timeoutThreshold") as f64;
                let judged = match sample.label.as_deref() {
                    Some("TRUE_POSITIVE") => text("asp_label_true_positive"),
                    Some(_) => text("asp_label_false_positive"),
                    None => String::new(),
                };
                ShownSample {
                    score: format!("{}/100", sample.score),
                    is_high,
                    user_id: sample.user_id,
                    channel: channel_name(&sample.channel_id, channels),
                    shadow: sample.shadow,
                    judged,
                    ago: ago(&sample.created_at),
                    preview: sample.content_preview.unwrap_or_default(),
                    signals: sample
                        .features
                        .signals
                        .into_iter()
                        .map(|(kind, score)| {
                            let name = if SIGNAL_NAMES.contains(&kind.as_str()) {
                                text(&format!("asp_sig_{kind}"))
                            } else {
                                kind
                            };
                            let score = match score {
                                Value::String(score) => score,
                                score => score.to_string(),
                            };
                            Signal { name, score }
                        })
                        .collect(),
                    id: sample.id,
                }
            })
            .collect();
        Self {
            pending_only,
            labels_needed: if labels_needed > 0 {
                let count = labels_needed.to_string();
                let needed = text_with("asp_labels_needed_count", &[("count", &count)]);
                format!("{needed} {}", text("asp_labels_needed_desc"))
            } else {
                String::new()
            },
            empty: text(if pending_only {
                "asp_no_detection_pending"
            } else {
                "asp_no_detection_all"
            }),
            samples,
        }
    }
}
