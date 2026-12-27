//! The rule tried: what the address and the form say of it, and where it is saved.
use runique::prelude::{serde_json::Value, *};

use super::{PATTERN, rule_in_service::InService, saved_rule::saved_rule};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_settings_cards::{Kind, Setting};
use page_settings_cards::{Config, listed};
use tools::writing::translated_texts::text;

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

/// The field of the free expression, which the server keeps nowhere.
pub(super) fn expression() -> SimField {
    SimField {
        name: PATTERN,
        label: text("sim_regex"),
        hint: text("sim_regex_hint"),
        lines: false,
        value: String::new(),
        min: 0,
        max: 300,
        placeholder: r"n[i1]tr[o0]\s*(free|gratuit)",
    }
}

pub(super) fn number(
    name: &'static str,
    label: &str,
    hint: &str,
    value: i64,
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
        value: value.to_string(),
        min,
        max,
        placeholder: "",
    }
}

pub(super) fn lines(
    name: &'static str,
    label: &str,
    hint: &str,
    value: &[String],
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
) -> Result<(Vec<SimField>, Option<InService>), Failure> {
    saved_rule(visit, kind).await.ok_or_else(|| {
        let why = text("arx_config_unavailable");
        Failure::refused(StatusCode::BAD_GATEWAY, &why)
    })
}
