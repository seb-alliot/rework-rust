//! The menus of a message.
use runique::prelude::Serialize;

use crate::{requests::Kind, server_content::emojis::PartialEmoji};

/// A menu among given choices, or among the members of the server.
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
