//! A message its author changed.
use runique::prelude::*;

use super::{
    case_button,
    changed_lines::{changed_lines, fit_whole},
    lang_of,
    memory::Remembered,
    text_file,
};
use crate::journal::{self, Entry, Who};
use base_database::db::now;
use base_discord::requests::messages::Embed;
use base_writing::format::iso_date;
use discord_shared::language::said;

const COLOUR: u32 = 0xf4_a261;

pub(super) async fn tell(db: &ADb, guild: u64, before: Remembered, after: &str) {
    let lang = lang_of(db, guild).await;
    let text = |name: &str| said(lang, &format!("y5_advancedLogs_{name}"));
    let old = before.content.as_str();
    let mut fields = vec![
        (text("channel"), format!("<#{}>", before.channel), true),
        (text("author"), before.author_named(), true),
    ];
    let mut files = Vec::new();
    if fit_whole(old, after) {
        let shown = |content: &str| {
            if content.trim().is_empty() {
                text("no_text")
            } else {
                content.to_string()
            }
        };
        fields.push((text("before"), shown(old), false));
        fields.push((text("after"), shown(after), false));
    } else {
        fields.push((text("changed_lines"), changed_lines(old, after), false));
        let whole = format!("=== Avant ===\n{old}\n\n=== Après ===\n{after}\n");
        files.push(text_file("message-modifie.txt", &whole));
    }
    let entry = Entry {
        guild,
        channel: Some(before.channel),
        kind: "message_edit",
        embed: Embed {
            title: text("edit_title"),
            color: COLOUR,
            fields,
            timestamp: iso_date(&now()),
            ..Embed::default()
        },
        buttons: vec![case_button(before.author, lang).await],
        by: Some(Who {
            id: before.author.to_string(),
            tag: before.author_tag,
            reason: None,
        }),
        files,
    };
    journal::tell(db, lang, entry).await;
}
