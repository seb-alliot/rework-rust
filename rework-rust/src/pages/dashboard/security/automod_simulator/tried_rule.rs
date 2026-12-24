//! The rule tried: what the address and the form say of it, and where it is saved.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{PATTERN, saved_rule::saved_rule};
use base::common::web::response::Failure;
use formulaires::security::{Kind, Setting};
use page_settings_cards::{Config, is_on, listed, whole_number_in};
use pages_core::dashboard::shared::{page::member_visit::Visit, writing::translated_texts::text};

/// The rules, with their icon and label.
pub(super) const KINDS: [(&str, &str, &str); 9] = [
    ("keywords", "type", "sim_kind_keywords"),
    ("links", "link", "sim_kind_links"),
    ("caps", "type", "sim_kind_caps"),
    ("emojis", "smile", "sim_kind_emojis"),
    ("mentions", "at-sign", "sim_kind_mentions"),
    ("everyone", "megaphone", "sim_kind_everyone"),
    ("spam", "clock", "sim_kind_spam"),
    ("scam", "shield-alert", "sim_kind_scam"),
    ("regex", "code", "sim_kind_regex"),
];

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    rule: String,
}

/// `lines`: a list, one item by line.
#[derive(Serialize)]
pub(super) struct SimField {
    pub(super) name: &'static str,
    label: String,
    hint: String,
    pub(super) lines: bool,
    value: String,
    min: i64,
    max: i64,
    placeholder: &'static str,
}

pub(super) fn number(
    name: &'static str,
    label: &str,
    hint: &str,
    value: Option<i64>,
    (min, max): (i64, i64),
) -> SimField {
    SimField {
        name,
        label: text(label),
        hint: if hint.is_empty() {
            String::new()
        } else {
            text(hint)
        },
        lines: false,
        value: value.map_or_else(String::new, |value| value.to_string()),
        min,
        max,
        placeholder: "",
    }
}

pub(super) fn lines(
    name: &'static str,
    label: &str,
    hint: &str,
    value: Vec<String>,
    placeholder: &'static str,
) -> SimField {
    SimField {
        name,
        label: text(label),
        hint: if hint.is_empty() {
            String::new()
        } else {
            text(hint)
        },
        lines: true,
        value: value.join("\n"),
        min: 0,
        max: 0,
        placeholder,
    }
}

impl Asked {
    pub(super) fn kind(&self) -> &'static str {
        KINDS
            .iter()
            .map(|(kind, ..)| *kind)
            .find(|kind| *kind == self.rule)
            .unwrap_or("keywords")
    }
}

impl SimField {
    pub(super) fn setting(&self) -> Setting {
        let kind = if self.lines {
            Kind::Lines { is_lowercase: true }
        } else if self.name == PATTERN {
            Kind::Text
        } else {
            Kind::Whole {
                min: self.min,
                max: self.max,
            }
        };
        setting(self.name, kind)
    }

    /// Shows what was sent instead of what is saved.
    pub(super) fn put_back(&mut self, sent: &Config) {
        self.value = match sent.get(self.name) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Array(_)) => listed(sent, self.name).join("\n"),
            _ => String::new(),
        };
    }
}

pub(super) fn setting(name: &str, kind: Kind) -> Setting {
    Setting {
        name: name.to_string(),
        kind,
    }
}

pub(super) async fn fields_of(
    visit: &Visit,
    kind: &str,
) -> Result<(Vec<SimField>, Option<Value>), Failure> {
    saved_rule(visit, kind).await.ok_or_else(|| {
        let why = text("arx_config_unavailable");
        Failure::refused(StatusCode::BAD_GATEWAY, &why)
    })
}

/// The fields of `kind`, as saved, and the rule in service when it is on.
pub(super) fn rule(kind: &str, saved: &Config, scam: &Config) -> (Vec<SimField>, Option<Value>) {
    let on = |name: &str| is_on(saved, name);
    let value = |name: &str, usual: i64| whole_number_in(saved, name).unwrap_or(usual);
    match kind {
        "spam" => (
            vec![
                number("limit", "sim_spam_limit", "", Some(value("spamLimit", 5)), (2, 50)),
                number("intervalSeconds", "sim_spam_interval", "", Some(value("spamIntervalSeconds", 5)), (1, 60)),
            ],
            on("spamEnabled").then(|| {
                json!({ "kind": kind, "limit": value("spamLimit", 5), "intervalSeconds": value("spamIntervalSeconds", 5) })
            }),
        ),
        "links" => (
            vec![lines("whitelist", "sim_links_whitelist", "sim_links_whitelist_hint", listed(saved, "linksWhitelist"), "discord.gg/monserveur")],
            on("linksEnabled").then(|| json!({ "kind": kind, "whitelist": listed(saved, "linksWhitelist") })),
        ),
        "caps" => (
            vec![
                number("thresholdPercent", "sim_caps_threshold", "", Some(value("capsThresholdPercent", 80)), (20, 100)),
                number("minLength", "sim_caps_min_length", "", Some(value("capsMinLength", 10)), (1, 200)),
            ],
            on("capsEnabled").then(|| {
                json!({ "kind": kind, "thresholdPercent": value("capsThresholdPercent", 80), "minLength": value("capsMinLength", 10) })
            }),
        ),
        "emojis" | "mentions" => {
            let (setting, switch, label) = if kind == "emojis" {
                ("emojisLimit", "emojisEnabled", "sim_emojis_limit")
            } else {
                ("mentionsLimit", "mentionsEnabled", "sim_mentions_limit")
            };
            (
                vec![number("limit", label, "sim_limit_hint", Some(value(setting, 5)), (1, 100))],
                on(switch).then(|| json!({ "kind": kind, "limit": value(setting, 5) })),
            )
        }
        "everyone" => (Vec::new(), on("antiEveryoneEnabled").then(|| json!({ "kind": kind }))),
        "regex" => (
            vec![SimField {
                name: PATTERN,
                label: text("sim_regex"),
                hint: text("sim_regex_hint"),
                lines: false,
                value: String::new(),
                min: 0,
                max: 300,
                placeholder: r"n[i1]tr[o0]\s*(free|gratuit)",
            }],
            None,
        ),
        "scam" => {
            let whitelist = listed(scam, "scamFilterWhitelist");
            let blocked = listed(scam, "scamFilterCustomDomains");
            (
                vec![
                    lines("whitelist", "sim_scam_whitelist", "sim_scam_whitelist_hint", whitelist.clone(), ""),
                    lines("customDomains", "sim_scam_blocked", "", blocked.clone(), ""),
                ],
                is_on(scam, "scamFilterEnabled")
                    .then(|| json!({ "kind": kind, "whitelist": whitelist, "customDomains": blocked })),
            )
        }
        _ => {
            let words = listed(saved, "customWords");
            let allowed = listed(saved, "customWordsAllowList");
            (
                vec![
                    lines("keywords", "sim_keywords", "sim_keywords_hint", words.clone(), "arnaque\n*nitro*\ngratuit*"),
                    lines("allowList", "sim_allowlist", "sim_allowlist_hint", allowed.clone(), ""),
                ],
                (on("customWordsEnabled") && !words.is_empty())
                    .then(|| json!({ "kind": "keywords", "keywords": words, "allowList": allowed })),
            )
        }
    }
}
