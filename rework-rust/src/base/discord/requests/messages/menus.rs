//! The menus of a message.
use runique::prelude::Serialize;

use crate::{
    requests::Kind,
    server_content::{emojis::PartialEmoji, server::kind},
};

/// A menu among given choices, or among the members, the roles or the channels of the server.
#[derive(Clone, Serialize)]
#[serde(untagged)]
pub enum Menu {
    Choices {
        #[serde(rename = "type")]
        kind: Kind<3>,
        #[serde(flatten)]
        asked: Asked,
        /// Twenty-five at the most.
        options: Vec<Choice>,
    },
    Members {
        #[serde(rename = "type")]
        kind: Kind<5>,
        #[serde(flatten)]
        asked: Asked,
    },
    Roles {
        #[serde(rename = "type")]
        kind: Kind<6>,
        #[serde(flatten)]
        asked: Asked,
        /// Those already ticked. Discord refuses one that is gone.
        #[serde(rename = "default_values", skip_serializing_if = "Vec::is_empty")]
        chosen: Vec<Chosen>,
    },
    Channels {
        #[serde(rename = "type")]
        kind: Kind<8>,
        #[serde(flatten)]
        asked: Asked,
        /// The kinds of channels shown.
        channel_types: Vec<u8>,
        #[serde(rename = "default_values", skip_serializing_if = "Vec::is_empty")]
        chosen: Vec<Chosen>,
    },
}

impl Menu {
    pub fn of_choices(asked: Asked, options: Vec<Choice>) -> Self {
        Self::Choices {
            kind: Kind,
            asked,
            options,
        }
    }

    pub fn of_members(asked: Asked) -> Self {
        Self::Members { kind: Kind, asked }
    }

    pub fn of_roles<'a>(asked: Asked, chosen: impl IntoIterator<Item = &'a str>) -> Self {
        let chosen = chosen.into_iter().map(|id| Chosen {
            id: id.to_string(),
            kind: "role",
        });
        Self::Roles {
            kind: Kind,
            asked,
            chosen: chosen.collect(),
        }
    }

    /// Among the channels where messages are written.
    pub fn of_text_channels(asked: Asked, chosen: Option<&str>) -> Self {
        let chosen = chosen.map(|id| Chosen {
            id: id.to_string(),
            kind: "channel",
        });
        Self::Channels {
            kind: Kind,
            asked,
            channel_types: vec![kind::TEXT, kind::ANNOUNCEMENT],
            chosen: chosen.into_iter().collect(),
        }
    }
}

/// What is already ticked in a menu of roles or of channels.
#[derive(Clone, Serialize)]
pub struct Chosen {
    id: String,
    #[serde(rename = "type")]
    kind: &'static str,
}

/// What a menu asks.
#[derive(Clone, Serialize)]
pub struct Asked {
    /// The name the bot knows the menu under.
    pub custom_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(rename = "min_values")]
    pub least: u8,
    #[serde(rename = "max_values")]
    pub most: u8,
    pub disabled: bool,
}

impl Asked {
    /// One answer, neither more nor less.
    pub fn one(custom_id: impl Into<String>, placeholder: impl Into<String>) -> Self {
        Self {
            custom_id: custom_id.into(),
            placeholder: Some(placeholder.into()),
            least: 1,
            most: 1,
            disabled: false,
        }
    }
}

#[derive(Clone, Default, Serialize)]
pub struct Choice {
    pub label: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emoji: Option<PartialEmoji>,
    #[serde(rename = "default")]
    pub is_chosen: bool,
}
