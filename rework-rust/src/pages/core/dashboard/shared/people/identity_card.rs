//! The parts of `components/data/identity_card.html`.
use runique::prelude::Serialize;

use crate::dashboard::shared::{
    people::{
        initial_avatars::{color_of, initial_of, own_avatar},
        shown_members::MemberFiles,
    },
    writing::{local_dates::LocalDate, translated_texts::text},
};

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

/// A line of the card.
#[derive(Serialize)]
pub struct CardFact {
    pub label: String,
    pub value: String,
    /// In place of the value, written where the browser is.
    pub date: Option<LocalDate>,
    pub href: Option<String>,
    pub image_url: Option<String>,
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

#[derive(Serialize)]
pub struct Badge {
    pub label: String,
    /// As `components/data/badge.html` names them.
    pub tone: &'static str,
    pub icon: &'static str,
}
