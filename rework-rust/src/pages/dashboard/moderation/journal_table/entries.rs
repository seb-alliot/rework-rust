//! An entry of the journal, and the line that shows it.
use runique::prelude::*;

use crate::details::{Author, Details, Names};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// What the bot writes for what it did by itself.
pub(super) const AUTOMATIC: &str = "Automatique";

/// What the bot writes for what Discord told it.
const FROM_DISCORD: &str = "discord";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub(super) user: String,
    pub action: String,
    pub module: String,
    pub event_type: String,
    source: Option<String>,
    pub(super) details: String,
    pub(super) channel_id: Option<String>,
    pub(super) date_iso: DateTime<Utc>,
}

#[derive(Deserialize)]
pub(super) struct Named {
    pub(super) id: String,
    pub(super) name: String,
}

/// An entry, with what its text says.
pub struct Line {
    pub entry: Entry,
    pub author: Author,
    pub channel: String,
    pub(super) details: Details,
}

impl Entry {
    pub fn is_of_discord(&self) -> bool {
        self.source.as_deref() == Some(FROM_DISCORD)
    }
}

impl Line {
    pub(super) fn of(entry: Entry, names: &Names) -> Self {
        let details = Details::of(&entry.details, entry.channel_id.as_deref(), names);
        Self {
            author: Author::of(&entry.user, &entry.details),
            channel: match details.channel_id() {
                None => text("lg_not_specified"),
                Some(id) => names
                    .channels
                    .get(id)
                    .map_or_else(|| text("lg_unknown_channel"), |name| format!("#{name}")),
            },
            details,
            entry,
        }
    }
}

pub(super) fn by_id(named: impl IntoIterator<Item = Named>) -> HashMap<String, String> {
    named
        .into_iter()
        .map(|named| (named.id, named.name))
        .collect()
}
