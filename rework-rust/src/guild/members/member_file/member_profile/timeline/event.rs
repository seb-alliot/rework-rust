//! An event of the timeline.
use std::borrow::Cow;

use runique::prelude::*;

use base_writing::{
    format::IsoDate,
    sent_values::{cut_text, length},
};

/// The longest text shown under an event.
const LONGEST_TEXT: usize = 220;

#[derive(Serialize)]
pub struct Event {
    pub(super) id: String,
    #[serde(rename = "type")]
    pub(super) kind: Cow<'static, str>,
    category: &'static str,
    pub(super) at: IsoDate,
    title: Cow<'static, str>,
    description: Option<String>,
    actor: Option<Actor>,
    /// The page of the dashboard that tells more.
    link: Option<Cow<'static, str>>,
    tone: &'static str,
}

#[derive(Serialize)]
pub(super) struct Actor {
    pub(super) id: Option<String>,
    pub(super) name: Option<String>,
}

impl Actor {
    pub(super) fn known(id: String, name: Option<String>) -> Option<Self> {
        Some(Self { id: Some(id), name })
    }

    /// Nobody without an identifier.
    pub(super) fn if_any(id: Option<String>, name: Option<String>) -> Option<Self> {
        id.and_then(|id| Self::known(id, name))
    }
}

impl Event {
    /// A neutral event with its title alone: the sources add the rest.
    pub(super) fn new(
        category: &'static str,
        kind: impl Into<Cow<'static, str>>,
        id: String,
        date: NaiveDateTime,
        title: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            id,
            kind: kind.into(),
            category,
            at: IsoDate(date),
            title: title.into(),
            description: None,
            actor: None,
            link: None,
            tone: "neutral",
        }
    }

    pub(super) fn described(mut self, description: Option<String>) -> Self {
        self.description = description;
        self
    }

    pub(super) fn by(mut self, actor: Option<Actor>) -> Self {
        self.actor = actor;
        self
    }

    pub(super) fn linked(mut self, link: impl Into<Cow<'static, str>>) -> Self {
        self.link = Some(link.into());
        self
    }

    pub(super) fn toned(mut self, tone: &'static str) -> Self {
        self.tone = tone;
        self
    }
}

/// `text` for the line under an event, shortened; nothing for an empty one.
pub(super) fn shortened(text: Option<&str>) -> Option<String> {
    shortened_to(text, LONGEST_TEXT)
}

pub(super) fn shortened_to(text: Option<&str>, longest: usize) -> Option<String> {
    let text = text.filter(|text| !text.is_empty())?;
    Some(if length(text) > longest {
        format!("{}…", cut_text(text, longest - 1))
    } else {
        text.to_string()
    })
}
