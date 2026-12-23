//! What the sheets of a channel (`channel_sheet/`) and of a server (`server_sheet/`)
//! are both made of: `components/analytics/sheet_parts.html` shows it.
use runique::prelude::*;

use super::filters::Asked as Chart;
use crate::pages::dashboard::shared::{
    form_choices::{Identity, ShownTag},
    initial_avatars::{color_of, initial_of, own_avatar},
    local_dates::LocalDate,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::text,
};

/// As `components/data/identity_card.html` takes it.
#[derive(Serialize)]
pub struct Picture {
    pub src: Option<String>,
    pub alt: String,
    pub href: Option<String>,
    pub initial: String,
    pub color: &'static str,
}

impl Picture {
    /// Someone, leading to their sheet for who may see it.
    pub fn of(files: &MemberFiles<'_>, id: &str, name: &str, avatar_url: Option<&str>) -> Self {
        Self {
            src: own_avatar(avatar_url),
            alt: name.to_string(),
            href: files.show(id, None, None).file,
            initial: initial_of(name),
            color: color_of(id),
        }
    }
}

/// A line of the identity card.
#[derive(Serialize)]
pub struct CardFact {
    label: String,
    value: String,
    date: Option<LocalDate>,
    href: Option<String>,
    image_url: Option<String>,
}

impl CardFact {
    pub fn new(label: &str, value: String) -> Self {
        Self {
            label: text(label),
            value,
            date: None,
            href: None,
            image_url: None,
        }
    }

    pub fn dated(label: &str, date: LocalDate) -> Self {
        Self {
            date: Some(date),
            ..Self::new(label, String::new())
        }
    }

    pub fn leading_to(self, href: String) -> Self {
        Self {
            href: Some(href),
            ..self
        }
    }
}

/// A line of a list of facts.
#[derive(Serialize)]
pub struct Fact {
    label: String,
    value: LocalDate,
    is_alert: bool,
}

impl Fact {
    pub fn new(label: &str, value: String) -> Self {
        Self::dated(label, LocalDate::said(value))
    }

    pub fn dated(label: &str, value: LocalDate) -> Self {
        Self {
            label: text(label),
            value,
            is_alert: false,
        }
    }

    pub fn alerting(self, is_alert: bool) -> Self {
        Self { is_alert, ..self }
    }
}

#[derive(Serialize)]
pub struct Badge {
    pub label: String,
    /// As `components/data/badge.html` names them.
    pub tone: &'static str,
    pub icon: &'static str,
}

/// Someone, with the tag of the server they show.
#[derive(Serialize)]
pub struct Person {
    member: ShownMember,
    tag: Option<ShownTag>,
}

impl Person {
    pub fn of(
        guild_id: &str,
        files: &MemberFiles<'_>,
        known: &HashMap<String, Identity>,
        id: &str,
        name: Option<&str>,
        avatar_url: Option<&str>,
    ) -> Self {
        Self {
            member: files.show(id, name, avatar_url),
            tag: known.get(id).and_then(|identity| identity.tag(guild_id)),
        }
    }
}

/// The address of a sheet: how its curve is drawn, and over how long.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    pub days: Option<String>,
    #[serde(flatten)]
    pub curve: Chart,
}
