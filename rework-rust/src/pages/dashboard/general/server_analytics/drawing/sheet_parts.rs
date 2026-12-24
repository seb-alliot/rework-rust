//! What the sheets of a channel (`channel_sheet/`) and of a server (`server_sheet/`)
//! are both made of: `components/analytics/sheet_parts.html` shows it.
use runique::prelude::*;

use crate::tools::filters::Asked as Chart;
use pages_core::dashboard::shared::{
    forms::form_choices::{Identity, ShownTag},
    people::shown_members::{MemberFiles, ShownMember},
    writing::{local_dates::LocalDate, translated_texts::text},
};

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
