//! What the journal says of an owner who leaves, comes back, or whose time is up: nobody
//! clicked, so the bot signs it.
use runique::translation::Lang;

use discord_shared::language::{said, said_with};
use guild_temp_voice::open;

use crate::{
    around::Around,
    journal::{self, Entry, Line},
};

pub fn own(lang: Lang, name: &str) -> String {
    said(lang, &format!("log_tempvoice_own_{name}"))
}

pub fn own_with(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    said_with(lang, &format!("log_tempvoice_own_{name}"), values)
}

pub fn reason(lang: Lang, why: String) -> Line {
    (said(lang, "log_tempvoice_field_reason"), why, false)
}

pub async fn note(around: &Around, channel_id: &str, label: String, lines: Vec<Line>) {
    let open = open::read(channel_id);
    let opened_by = open.as_ref().and_then(|open| open.generator_id.as_deref());
    let category_id = around.category_of(channel_id, opened_by);
    note_in(around, channel_id, category_id, label, lines).await;
}

/// [`note`] for a channel that is gone, whose category only the caller knows.
pub async fn note_in(
    around: &Around,
    channel_id: &str,
    category_id: Option<&str>,
    label: String,
    lines: Vec<Line>,
) {
    let entry = Entry {
        channel_id,
        category_id,
        actor: None,
        label,
        lines,
        is_error: false,
    };
    journal::write(around, entry).await;
}
