//! What a message is made of besides its text: buttons, menus, and the parts of
//! Discord's newer messages.
use runique::prelude::Serialize;

use super::{
    action_card::{MenuGroup, OverflowMenu},
    menus::Menu,
};
use crate::{requests::Kind, server_content::emojis::PartialEmoji};

/// One part of a message.
#[derive(Clone, Serialize)]
#[serde(untagged)]
pub enum Component {
    Buttons(Row<Button>),
    Choices(Row<Menu>),
    Actions(Row<Action>),
    Section(Section),
    Text(Text),
    Gallery(Gallery),
    Separator(Separator),
    Container(Container),
    Folded(Folded),
}

impl Component {
    /// Five buttons at the most.
    pub fn buttons(buttons: Vec<Button>) -> Self {
        Self::Buttons(Row::of(buttons))
    }

    pub fn menu(menu: Menu) -> Self {
        Self::Choices(Row::of(vec![menu]))
    }

    /// Buttons, then the menu of what else can be done; `None` when there is neither.
    /// Discord only takes the menu in its newer messages.
    pub fn actions(buttons: Vec<Button>, mut menu: Vec<MenuGroup>) -> Option<Self> {
        menu.retain(|group| !group.is_empty());
        let mut actions: Vec<Action> = buttons.into_iter().map(Action::Button).collect();
        if !menu.is_empty() {
            actions.push(Action::Menu(OverflowMenu::of(menu)));
        }
        (!actions.is_empty()).then(|| Self::Actions(Row::of(actions)))
    }

    pub fn text(content: impl Into<String>) -> Self {
        Self::Text(Text::new(content))
    }

    /// Texts, three at the most, beside a picture or a button.
    pub fn section(texts: Vec<Text>, accessory: Accessory) -> Self {
        Self::Section(Section {
            kind: Kind,
            components: texts,
            accessory,
        })
    }

    /// Pictures by address, ten at the most.
    pub fn gallery(urls: impl IntoIterator<Item = String>) -> Self {
        let items = urls.into_iter().map(|url| Picture {
            media: Media { url },
        });
        Self::Gallery(Gallery {
            kind: Kind,
            items: items.collect(),
        })
    }

    /// A space between two parts, with a line or not.
    pub fn separator(has_line: bool) -> Self {
        const SMALL: u8 = 1;

        Self::Separator(Separator {
            kind: Kind,
            divider: has_line,
            spacing: SMALL,
        })
    }

    /// A line with more space around it.
    pub fn wide_separator() -> Self {
        const LARGE: u8 = 2;

        Self::Separator(Separator {
            kind: Kind,
            divider: true,
            spacing: LARGE,
        })
    }

    pub fn container(color: Option<u32>, parts: Vec<Self>) -> Self {
        Self::Container(Container {
            kind: Kind,
            accent_color: color,
            components: parts,
        })
    }

    /// Parts hidden under a label until the member opens them.
    pub fn folded(
        label: impl Into<String>,
        description: impl Into<String>,
        parts: Vec<Self>,
    ) -> Self {
        Self::Folded(Folded {
            kind: Kind,
            items: vec![FoldedItem {
                label: label.into(),
                description: description.into(),
                components: parts,
            }],
        })
    }

    /// Whether Discord only takes it in its newer messages.
    pub(super) fn is_of_containers(&self) -> bool {
        !matches!(self, Self::Buttons(_) | Self::Choices(_))
    }

    /// Whether it is a row with the button the bot knows as `custom_id`.
    pub(super) fn has_button(&self, custom_id: &str) -> bool {
        let Self::Buttons(row) = self else {
            return false;
        };
        let mut names = row.components.iter().map(|button| &button.custom_id);
        names.any(|name| name.as_deref() == Some(custom_id))
    }
}

#[derive(Clone, Serialize)]
pub struct Row<T> {
    #[serde(rename = "type")]
    kind: Kind<1>,
    components: Vec<T>,
}

impl<T> Row<T> {
    fn of(components: Vec<T>) -> Self {
        Self {
            kind: Kind,
            components,
        }
    }
}

/// What a row of actions holds.
#[derive(Clone, Serialize)]
#[serde(untagged)]
pub enum Action {
    Button(Button),
    Menu(OverflowMenu),
}

/// How a button looks, under Discord's numbers.
#[derive(Clone, Copy)]
pub enum Style {
    Primary = 1,
    Secondary = 2,
    Success = 3,
    Danger = 4,
}

#[derive(Clone, Serialize)]
pub struct Button {
    #[serde(rename = "type")]
    kind: Kind<2>,
    style: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    emoji: Option<PartialEmoji>,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    disabled: bool,
}

impl Button {
    /// A button the bot answers to, by the name it knows it under.
    pub fn new(style: Style, custom_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            custom_id: Some(custom_id.into()),
            ..Self::looking(style as u8, label.into())
        }
    }

    /// A button leading to an address.
    pub fn link(url: impl Into<String>, label: impl Into<String>) -> Self {
        const LINK: u8 = 5;

        Self {
            url: Some(url.into()),
            ..Self::looking(LINK, label.into())
        }
    }

    fn looking(style: u8, label: String) -> Self {
        Self {
            kind: Kind,
            style,
            label: (!label.is_empty()).then_some(label),
            emoji: None,
            custom_id: None,
            url: None,
            disabled: false,
        }
    }

    /// `emoji` as a message writes it.
    pub fn with_emoji(mut self, emoji: &str) -> Self {
        self.emoji = PartialEmoji::written(emoji);
        self
    }

    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.disabled = is_disabled;
        self
    }
}

#[derive(Clone, Serialize)]
pub struct Section {
    #[serde(rename = "type")]
    kind: Kind<9>,
    components: Vec<Text>,
    accessory: Accessory,
}

/// What sits beside the texts of a section.
#[derive(Clone, Serialize)]
#[serde(untagged)]
pub enum Accessory {
    Button(Button),
    Thumbnail(Thumbnail),
}

impl Accessory {
    pub fn thumbnail(url: impl Into<String>) -> Self {
        let media = Media { url: url.into() };
        Self::Thumbnail(Thumbnail { kind: Kind, media })
    }
}

#[derive(Clone, Serialize)]
pub struct Text {
    #[serde(rename = "type")]
    kind: Kind<10>,
    content: String,
}

impl Text {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            kind: Kind,
            content: content.into(),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Thumbnail {
    #[serde(rename = "type")]
    kind: Kind<11>,
    media: Media,
}

#[derive(Clone, Serialize)]
pub struct Gallery {
    #[serde(rename = "type")]
    kind: Kind<12>,
    items: Vec<Picture>,
}

#[derive(Clone, Serialize)]
struct Picture {
    media: Media,
}

#[derive(Clone, Serialize)]
struct Media {
    url: String,
}

#[derive(Clone, Serialize)]
pub struct Separator {
    #[serde(rename = "type")]
    kind: Kind<14>,
    divider: bool,
    spacing: u8,
}

#[derive(Clone, Serialize)]
pub struct Container {
    #[serde(rename = "type")]
    kind: Kind<17>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accent_color: Option<u32>,
    components: Vec<Component>,
}

#[derive(Clone, Serialize)]
pub struct Folded {
    #[serde(rename = "type")]
    kind: Kind<24>,
    items: Vec<FoldedItem>,
}

#[derive(Clone, Serialize)]
struct FoldedItem {
    label: String,
    description: String,
    components: Vec<Component>,
}
