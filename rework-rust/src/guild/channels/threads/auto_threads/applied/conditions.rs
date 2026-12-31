//! Which messages open a thread.
use runique::prelude::{LazyLock, Regex, serde_json::Value};

use super::{Configuration, Facts, LONGEST_TEXT, pattern, spaces::trimmed};
use crate::threads::auto_threads::sent_configuration::CUSTOM;
use base_writing::{
    format::is_script_space,
    sent_values::{length, number_in},
    staff_patterns::Pattern,
};

static LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i-u:https?)://[^\s<>]").expect("the pattern of a link is a valid one")
});

pub enum Trigger {
    All,
    Text,
    Links,
    Media,
    Custom(Option<Condition>),
}

/// A condition as it was checked when it was saved.
pub struct Condition {
    is_reversed: bool,
    asks: Asks,
}

/// The words are in small letters.
enum Asks {
    Every(Vec<Condition>),
    /// One of them at the least; a group of none asks for nothing.
    Any(Vec<Condition>),
    Nothing,
    Text,
    Link,
    Media,
    Attachment,
    Holds(String),
    StartsWith(String),
    /// `None` for a pattern that can't be tried.
    Matches(Option<Pattern>),
    AtLeast(f64),
    AtMost(f64),
    OneOfRoles(Vec<String>),
    OneOfMembers(Vec<String>),
    Bot,
    Webhook,
    Reply,
}

impl Trigger {
    pub fn of(chosen: &Configuration) -> Self {
        match chosen.trigger.as_str() {
            "text" => Self::Text,
            "links" => Self::Links,
            "media" => Self::Media,
            CUSTOM => Self::Custom(chosen.conditions.as_ref().map(Condition::of)),
            _ => Self::All,
        }
    }

    pub fn accepts(&self, facts: &Facts) -> bool {
        match self {
            Self::All | Self::Custom(None) => true,
            Self::Text => has_text(facts),
            Self::Links => LINK.is_match(&facts.content),
            Self::Media => facts.media > 0,
            Self::Custom(Some(condition)) => condition.is_met(facts),
        }
    }
}

fn has_text(facts: &Facts) -> bool {
    !trimmed(&facts.content).is_empty()
}

impl Condition {
    fn of(saved: &Value) -> Self {
        Self {
            is_reversed: saved["negate"] == Value::Bool(true),
            asks: Asks::of(saved),
        }
    }

    fn is_met(&self, facts: &Facts) -> bool {
        self.asks.are_met(facts) != self.is_reversed
    }
}

impl Asks {
    fn of(saved: &Value) -> Self {
        if saved["kind"].as_str() == Some("group") {
            let children = saved["children"].as_array().into_iter().flatten();
            let children = children.map(Condition::of).collect();
            return if saved["op"].as_str() == Some("any") {
                Self::Any(children)
            } else {
                Self::Every(children)
            };
        }
        let value = saved["value"].as_str().unwrap_or_default();
        let words = || value.to_lowercase();
        let signs = || number_in(value).unwrap_or(0.0);
        let ids = || {
            let ids = saved["ids"].as_array().into_iter().flatten();
            ids.filter_map(Value::as_str).map(str::to_string).collect()
        };
        match saved["type"].as_str().unwrap_or_default() {
            "has_text" => Self::Text,
            "has_link" => Self::Link,
            "has_media" => Self::Media,
            "has_attachment" => Self::Attachment,
            "contains" => Self::Holds(words()),
            "starts_with" => Self::StartsWith(words()),
            "matches_regex" => Self::Matches(pattern(value)),
            "min_length" => Self::AtLeast(signs()),
            "max_length" => Self::AtMost(signs()),
            "author_has_role" => Self::OneOfRoles(ids()),
            "author_is" => Self::OneOfMembers(ids()),
            "is_bot" => Self::Bot,
            "is_webhook" => Self::Webhook,
            "is_reply" => Self::Reply,
            _ => Self::Nothing,
        }
    }

    fn are_met(&self, facts: &Facts) -> bool {
        let content = facts.content.as_str();
        let signs = || length(trimmed(content)) as f64;
        match self {
            Self::Every(children) => children.iter().all(|child| child.is_met(facts)),
            Self::Any(children) => {
                children.is_empty() || children.iter().any(|child| child.is_met(facts))
            }
            Self::Nothing => true,
            Self::Text => has_text(facts),
            Self::Link => LINK.is_match(content),
            Self::Media => facts.media > 0,
            Self::Attachment => facts.attachments > 0,
            Self::Holds(words) => content.to_lowercase().contains(words),
            Self::StartsWith(words) => {
                let content = content.trim_start_matches(is_script_space).to_lowercase();
                content.starts_with(words)
            }
            Self::Matches(pattern) => pattern
                .as_ref()
                .is_some_and(|pattern| pattern.is_found(content, LONGEST_TEXT)),
            Self::AtLeast(least) => signs() >= *least,
            Self::AtMost(most) => signs() <= *most,
            Self::OneOfRoles(ids) => ids.iter().any(|id| facts.role_ids.contains(id)),
            Self::OneOfMembers(ids) => ids.contains(&facts.author_id),
            Self::Bot => facts.is_bot && !facts.is_webhook,
            Self::Webhook => facts.is_webhook,
            Self::Reply => facts.is_reply,
        }
    }
}
