//! The card of the messages members and the staff act on: two buttons at the most, and
//! what else can be done in the menu beside them.
// Bot: actionMenu.ts.
use runique::prelude::Serialize;

use super::{
    components::{Button, Component},
    message::Message,
};
use crate::requests::Kind;

/// The menu beside the buttons, whose actions the bot knows by their names.
#[derive(Clone, Serialize)]
pub struct OverflowMenu {
    #[serde(rename = "type")]
    kind: Kind<25>,
    groups: Vec<MenuGroup>,
}

impl OverflowMenu {
    pub(super) fn of(groups: Vec<MenuGroup>) -> Self {
        Self { kind: Kind, groups }
    }
}

/// Actions under one title: those of the author, of the members, of the staff.
#[derive(Clone, Serialize)]
pub struct MenuGroup {
    label: String,
    components: Vec<MenuAction>,
}

impl MenuGroup {
    pub fn new(label: impl Into<String>, actions: Vec<MenuAction>) -> Self {
        Self {
            label: label.into(),
            components: actions,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

#[derive(Clone, Serialize)]
pub struct MenuAction {
    #[serde(rename = "type")]
    kind: Kind<26>,
    style: u8,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
}

impl MenuAction {
    /// An action the bot answers to, by the name it knows it under.
    pub fn new(custom_id: impl Into<String>, label: impl Into<String>) -> Self {
        const USUAL: u8 = 1;

        Self {
            custom_id: Some(custom_id.into()),
            ..Self::looking(USUAL, label.into())
        }
    }

    /// The same for what can't be undone.
    pub fn dangerous(custom_id: impl Into<String>, label: impl Into<String>) -> Self {
        const DANGER: u8 = 2;

        Self {
            custom_id: Some(custom_id.into()),
            ..Self::looking(DANGER, label.into())
        }
    }

    pub fn link(url: impl Into<String>, label: impl Into<String>) -> Self {
        const LINK: u8 = 3;

        Self {
            url: Some(url.into()),
            ..Self::looking(LINK, label.into())
        }
    }

    fn looking(style: u8, label: String) -> Self {
        Self {
            kind: Kind,
            style,
            label,
            description: None,
            custom_id: None,
            url: None,
        }
    }

    /// Who may do it: everybody sees the menu.
    pub fn described(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// A title, what it says, a quiet line, then what can be done, in one frame.
#[derive(Default)]
pub struct ActionCard {
    pub color: u32,
    pub title: String,
    /// The empty ones are left out.
    pub body: Vec<String>,
    pub image: Option<String>,
    /// Quiet facts under the text, on one line.
    pub facts: Vec<String>,
    pub buttons: Vec<Button>,
    pub menu: Vec<MenuGroup>,
}

impl From<ActionCard> for Message {
    fn from(card: ActionCard) -> Self {
        let body = card.body.into_iter().filter(|text| !text.is_empty());
        let mut parts = vec![Component::text(format!("### {}", card.title))];
        parts.extend(body.map(Component::text));
        parts.extend(card.image.map(|image| Component::gallery([image])));
        if !card.facts.is_empty() {
            parts.push(Component::text(format!("-# {}", card.facts.join(" · "))));
        }
        parts.extend(Component::actions(card.buttons, card.menu));
        Self::components(vec![Component::container(Some(card.color), parts)])
    }
}
