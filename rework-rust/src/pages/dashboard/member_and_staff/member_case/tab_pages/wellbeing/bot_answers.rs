//! What the bot answers about the follow-up of a member.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{Followed, ShownNote};
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::text,
};

/// `/wellbeing/cases`, and `/wellbeing/cases/{id}` for the case opened.
#[derive(Deserialize)]
pub(super) struct Cases {
    pub(super) cases: Vec<Header>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Header {
    pub(super) id: String,
    title: String,
    pub(super) status: String,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub(super) struct Opened {
    pub(super) item: Item,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Item {
    #[serde(flatten)]
    pub(super) header: Header,
    pub(super) created_by_name: Option<String>,
    pub(super) summary: String,
    #[serde(default)]
    pub(super) notes: Vec<Note>,
}

/// `/wellbeing/profiles/{id}`: `None` until a first note is written.
#[derive(Deserialize)]
pub(super) struct OpenedFile {
    pub(super) profile: Option<File>,
}

#[derive(Deserialize)]
pub(super) struct File {
    #[serde(default)]
    pub(super) notes: Vec<Note>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Note {
    author_name: String,
    content: String,
    #[serde(default)]
    sensitive: bool,
    created_at: DateTime<Utc>,
}

impl Header {
    pub(super) fn shown(self, zone: &Tz) -> Followed {
        Followed {
            status: match self.status.as_str() {
                "OPEN" => text("wb_status_open"),
                "MONITORING" => text("wb_status_monitoring"),
                "CLOSED" => text("wb_status_closed"),
                _ => self.status,
            },
            date: LocalDate::of(&self.created_at, Written::DayAndTime, zone),
            id: self.id,
            title: self.title,
            content: None,
        }
    }
}

impl Note {
    pub(super) fn shown(self, zone: &Tz) -> ShownNote {
        ShownNote {
            date: LocalDate::of(&self.created_at, Written::DayAndTime, zone),
            author: self.author_name,
            content: self.content,
            is_sensitive: self.sensitive,
        }
    }
}
