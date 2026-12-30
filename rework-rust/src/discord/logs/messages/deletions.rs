//! A message deleted, or many at once.
use runique::{prelude::*, translation::Lang};

use super::{
    case_button, lang_of,
    memory::{File, Remembered},
    text_file,
};
use crate::{
    audit_feed,
    journal::{self, Entry, Who},
};
use base_database::db::now;
use base_discord::requests::{api::HTTP, attached_files::AttachedFile, messages::Embed};
use base_writing::{format::iso_date, sent_values::length};
use discord_shared::language::{said, said_with};
use guild_discord_logs::{publication_settings, publishing::cut};

const ONE_COLOUR: u32 = 0xe6_3946;
const MANY_COLOUR: u32 = 0xbc_4749;
const LONGEST_VALUE: usize = 1000;
/// How many files and stickers are named.
const MOST_NAMED: usize = 5;
const MOST_AUTHORS: usize = 8;
const MOST_COPIES: usize = 4;
/// What a bot may send to a server without boosts.
const MOST_COPIED_BYTES: u64 = 10 * 1024 * 1024;
const LONGEST_COPY: Duration = Duration::from_secs(5);

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("y5_advancedLogs_{name}"))
}

pub(super) async fn tell_one(db: &ADb, guild: u64, message: Remembered) {
    let lang = lang_of(db, guild).await;
    let who = audit_feed::who_deleted(guild, &message).await;
    let mut embed = about(&message, &who, lang);
    let mut files = Vec::new();
    // The journal cuts it.
    if length(&message.content) > LONGEST_VALUE {
        files.push(text_file("message-supprime.txt", &message.content));
    }
    if !message.files.is_empty() && are_copied(db, guild).await {
        let copies = copies_of(&message.files).await;
        if !copies.is_empty() {
            let count = copies.len().to_string();
            let told = said_with(lang, "y5_advancedLogs_copies_value", &[("count", &count)]);
            embed.fields.push((text(lang, "copies_name"), told, false));
            files.extend(copies);
        }
    }
    let entry = Entry {
        guild,
        channel: Some(message.channel),
        kind: "message_delete",
        embed,
        by: Some(who),
        buttons: vec![case_button(message.author, lang).await],
        files,
    };
    journal::tell(db, lang, entry).await;
}

fn about(message: &Remembered, who: &Who, lang: Lang) -> Embed {
    let content = if message.content.trim().is_empty() {
        text(lang, "no_text")
    } else {
        cut(&message.content, LONGEST_VALUE)
    };
    let files = if message.files.is_empty() {
        text(lang, "no_attachment")
    } else {
        let files = message.files.iter().take(MOST_NAMED);
        let files: Vec<String> = files.map(|file| format!("• {}", file.url)).collect();
        cut(&files.join("\n"), LONGEST_VALUE)
    };
    let mut fields = vec![
        (
            text(lang, "channel"),
            format!("<#{}>", message.channel),
            true,
        ),
        (text(lang, "author"), message.author_named(), true),
        (text(lang, "deleted_by"), who.named(), true),
        (text(lang, "content"), content, false),
        (text(lang, "attachments"), files, false),
    ];
    // Few messages have one: the field is only there then.
    let stickers = &message.stickers;
    if !stickers.is_empty() {
        let label = if stickers.len() > 1 {
            "stickers"
        } else {
            "sticker"
        };
        let named = stickers.iter().take(MOST_NAMED);
        let named = named.map(|sticker| format!("• [{}]({})", sticker.name, sticker.url));
        let named = named.collect::<Vec<_>>().join("\n");
        fields.push((text(lang, label), named, false));
    }
    let picture = stickers.iter().find(|sticker| sticker.is_picture);
    Embed {
        title: text(lang, "delete_title"),
        color: ONE_COLOUR,
        fields,
        thumbnail: picture.map(|sticker| sticker.url.clone()),
        timestamp: iso_date(&now()),
        ..Embed::default()
    }
}

/// Whether the server wants the files of the deleted messages copied.
async fn are_copied(db: &ADb, guild: u64) -> bool {
    match publication_settings::saved(db, &guild.to_string()).await {
        Ok(saved) => saved.attachment_copy,
        Err(error) => {
            tracing::warn!(%error, guild, "copie des pièces jointes non vérifiée");
            false
        }
    }
}

/// Discord still serves them a moment: those already gone are left out.
async fn copies_of(files: &[File]) -> Vec<AttachedFile> {
    let mut copies = Vec::new();
    let mut total = 0_u64;
    for file in files.iter().take(MOST_COPIES) {
        if total + file.size > MOST_COPIED_BYTES {
            continue;
        }
        if let Some(content) = download(file).await {
            total += content.len() as u64;
            copies.push(AttachedFile {
                name: file.name.clone(),
                content,
            });
        }
    }
    copies
}

async fn download(file: &File) -> Option<Vec<u8>> {
    let address = if file.proxy_url.is_empty() {
        &file.url
    } else {
        &file.proxy_url
    };
    let answer = HTTP.get(address).timeout(LONGEST_COPY).send().await.ok()?;
    let answer = answer.error_for_status().ok()?;
    Some(answer.bytes().await.ok()?.to_vec())
}

/// `known` are those of the messages still remembered.
pub(super) async fn tell_many(
    db: &ADb,
    guild: u64,
    channel: u64,
    count: usize,
    known: &[Remembered],
) {
    let lang = lang_of(db, guild).await;
    let who = audit_feed::who_deleted_many(guild, channel, count).await;
    let by = who.as_ref().map(Who::named);
    let fields = vec![
        (text(lang, "channel"), format!("<#{channel}>"), true),
        (text(lang, "deleted_count"), count.to_string(), true),
        (
            text(lang, "deleted_by"),
            by.unwrap_or_else(|| text(lang, "unknown")),
            true,
        ),
        (
            text(lang, "estimated_authors"),
            authors_of(known).unwrap_or_else(|| text(lang, "bulk_unknown_author")),
            false,
        ),
    ];
    let entry = Entry {
        guild,
        channel: Some(channel),
        kind: "message_bulk_delete",
        embed: Embed {
            title: text(lang, "bulk_title"),
            color: MANY_COLOUR,
            fields,
            timestamp: iso_date(&now()),
            ..Embed::default()
        },
        by: who,
        buttons: Vec::new(),
        files: Vec::new(),
    };
    journal::tell(db, lang, entry).await;
}

/// Who wrote the most of them.
fn authors_of(known: &[Remembered]) -> Option<String> {
    let mut counts: Vec<(u64, &str, usize)> = Vec::new();
    for message in known {
        match counts.iter_mut().find(|(id, ..)| *id == message.author) {
            Some((.., count)) => *count += 1,
            None => counts.push((message.author, &message.author_tag, 1)),
        }
    }
    counts.sort_by_key(|(.., count)| std::cmp::Reverse(*count));
    let lines = counts.iter().take(MOST_AUTHORS);
    let lines = lines.map(|(id, tag, count)| format!("• {tag} ({id}): {count}"));
    let lines = lines.collect::<Vec<_>>().join("\n");
    (!lines.is_empty()).then_some(lines)
}
