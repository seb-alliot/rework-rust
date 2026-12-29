//! The entries of a transcript, as `transcript_entries` lists them.
use std::collections::BTreeSet;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::bot_answers::{Entry, Meta, Party};
use tools::{
    page::page_links::link_to,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{text, text_with},
    },
};

const MASKED: &str = "███";

pub const SUMMARY: &str = "summary";
pub const CONTENT: &str = "content";
/// Before the name of one of the fields of an entry.
const FIELD_PREFIX: &str = "fields.";

#[derive(Serialize)]
pub struct ShownEntries {
    id: String,
    address: String,
    is_editable: bool,
    types: BTreeSet<String>,
    masks: Vec<MaskChoice>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct MaskChoice {
    field: String,
    label: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    date: LocalDate,
    #[serde(rename = "type")]
    kind: String,
    actor: String,
    target: String,
    summary: Piece,
    content: Option<Piece>,
    fields: Vec<Piece>,
    roles: Vec<RoleLink>,
    searched: String,
    is_deleted: bool,
    is_gone: bool,
    has_members: bool,
}

/// A text that can be masked.
#[derive(Serialize)]
struct Piece {
    field: String,
    label: String,
    value: String,
    is_masked: bool,
}

#[derive(Serialize)]
struct RoleLink {
    name: String,
    address: String,
    label: String,
}

/// What the entries are drawn with.
pub struct Around<'a> {
    pub guild_id: &'a str,
    pub address: String,
    pub is_editable: bool,
    pub meta: &'a Meta,
    pub roles: &'a HashMap<String, String>,
    pub zone: &'a Tz,
}

impl ShownEntries {
    pub fn of(entries: &[Entry], around: &Around<'_>) -> Self {
        let rows: Vec<Row> = entries.iter().map(|entry| around.row(entry)).collect();
        Self {
            id: around.meta.id.clone(),
            address: around.address.clone(),
            is_editable: around.is_editable,
            types: rows.iter().map(|row| row.kind.clone()).collect(),
            masks: masks_of(&rows),
            rows,
        }
    }
}

/// The fields the entries hold, once each.
fn masks_of(rows: &[Row]) -> Vec<MaskChoice> {
    let summaries = rows.iter().map(|row| &row.summary);
    let contents = rows.iter().filter_map(|row| row.content.as_ref());
    let fields = rows.iter().flat_map(|row| &row.fields);
    let mut seen = HashSet::new();
    summaries
        .chain(contents)
        .chain(fields)
        .filter(|piece| seen.insert(piece.field.as_str()))
        .map(|piece| MaskChoice {
            field: piece.field.clone(),
            label: piece.label.clone(),
        })
        .collect()
}

impl Around<'_> {
    fn row(&self, entry: &Entry) -> Row {
        let summary = self.summary(entry);
        let content = self.content(entry);
        let fields = self.fields(entry);
        let actor = self.named(entry.actor.as_ref());
        let target = self.named(entry.target.as_ref());
        let pieces = content.iter().chain(&fields);
        let searched = [&entry.kind, &actor, &target, &summary.value]
            .into_iter()
            .chain(pieces.flat_map(|piece| [&piece.label, &piece.value]))
            .filter(|text| !text.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        let hides_content = content.as_ref().is_some_and(|content| content.is_masked);
        Row {
            id: entry.id.clone(),
            date: self.date(&entry.at),
            kind: entry.kind.clone(),
            roles: self.roles(entry, hides_content),
            is_deleted: entry.deleted,
            is_gone: is_gone(entry, self.meta),
            has_members: !members_to_rename(entry, self.meta).is_empty(),
            actor,
            target,
            summary,
            content,
            fields,
            searched,
        }
    }

    fn date(&self, at: &str) -> LocalDate {
        match at.parse::<DateTime<Utc>>() {
            Ok(date) => LocalDate::of(&date, Written::Precise, self.zone),
            Err(_) => LocalDate::said(at.to_string()),
        }
    }

    /// Their name, or their pseudonym.
    fn named(&self, party: Option<&Party>) -> String {
        let Some(party) = party else {
            return String::new();
        };
        let renamed = &self.meta.pseudonymize;
        let rank = party
            .id
            .as_ref()
            .and_then(|id| renamed.iter().position(|other| other == id));
        rank.map_or_else(|| party.shown().to_string(), pseudonym)
    }

    /// The text of a message is masked as its content.
    fn summary(&self, entry: &Entry) -> Piece {
        let (field, label) = if self.meta.is_of_logs() {
            (SUMMARY, "tl_field_summary")
        } else {
            (CONTENT, "tl_field_content")
        };
        self.piece(entry, field.to_string(), text(label), &entry.summary)
    }

    /// The bot doesn't send what is masked: its place is still shown, to unmask it.
    fn content(&self, entry: &Entry) -> Option<Piece> {
        if !self.meta.is_of_logs() {
            return None;
        }
        let written = entry.content.as_deref().unwrap_or_default();
        let label = text("tl_field_content");
        let content = self.piece(entry, CONTENT.to_string(), label, written);
        Some(content).filter(|content| !content.value.is_empty())
    }

    fn fields(&self, entry: &Entry) -> Vec<Piece> {
        let sent = entry.fields.iter().map(|field| {
            let path = format!("{FIELD_PREFIX}{}", field.name);
            self.piece(entry, path, field.name.clone(), &field.value)
        });
        let mut fields: Vec<Piece> = sent.collect();
        let masks = self.meta.masks.iter();
        for mask in masks.filter(|mask| mask.entry_id == entry.id) {
            let Some(name) = mask.field.strip_prefix(FIELD_PREFIX) else {
                continue;
            };
            if !fields.iter().any(|field| field.field == mask.field) {
                fields.push(self.piece(entry, mask.field.clone(), name.to_string(), ""));
            }
        }
        fields
    }

    fn piece(&self, entry: &Entry, field: String, label: String, value: &str) -> Piece {
        let masks = &self.meta.masks;
        let is_masked = masks
            .iter()
            .any(|mask| mask.entry_id == entry.id && mask.field == field);
        Piece {
            field,
            label,
            value: if is_masked { MASKED } else { value }.to_string(),
            is_masked,
        }
    }

    /// Those tied to the entry, then those its content mentions.
    fn roles(&self, entry: &Entry, hides_content: bool) -> Vec<RoleLink> {
        let content = entry.content.as_deref().filter(|_| !hides_content);
        let mentioned = mentioned_roles(content.unwrap_or_default());
        let mut seen = HashSet::new();
        entry
            .role_ids
            .iter()
            .map(String::as_str)
            .chain(mentioned)
            .filter(|id| seen.insert(*id))
            .filter_map(|id| {
                let name = self.roles.get(id)?;
                Some(RoleLink {
                    name: name.clone(),
                    address: link_to(self.guild_id, &format!("/roles/{id}")),
                    label: text_with("lgj_open_role_named", &[("name", name)]),
                })
            })
            .collect()
    }
}

/// The roles in the mentions `<@&123>` of `content`.
fn mentioned_roles(content: &str) -> Vec<&str> {
    let mentions = content.split("<@&").skip(1);
    mentions
        .filter_map(|rest| rest.split_once('>'))
        .map(|(id, _)| id)
        .filter(|id| (15..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit()))
        .collect()
}

/// `Member A`, `Member B`, then `Member AA` after Z.
fn pseudonym(rank: usize) -> String {
    let mut letters = Vec::new();
    let mut left = rank + 1;
    while left > 0 {
        left -= 1;
        letters.push(char::from(b'A' + (left % 26) as u8));
        left /= 26;
    }
    let letters: String = letters.into_iter().rev().collect();
    format!("{} {letters}", text("tl_pseudonym_prefix"))
}

pub fn is_gone(entry: &Entry, meta: &Meta) -> bool {
    entry.removed || meta.removed_entry_ids.contains(&entry.id)
}

/// Whether `field` can be masked in `entry`, or is already.
pub fn holds(entry: &Entry, meta: &Meta, field: &str) -> bool {
    let is_masked =
        |mask: &super::bot_answers::Mask| mask.entry_id == entry.id && mask.field == field;
    if meta.masks.iter().any(is_masked) {
        return true;
    }
    match field {
        SUMMARY => meta.is_of_logs(),
        CONTENT if !meta.is_of_logs() => true,
        CONTENT => entry.content.as_ref().is_some_and(|text| !text.is_empty()),
        _ => field
            .strip_prefix(FIELD_PREFIX)
            .is_some_and(|name| entry.fields.iter().any(|held| held.name == name)),
    }
}

/// Who is in `entry` under their own name.
pub fn members_to_rename<'a>(entry: &'a Entry, meta: &Meta) -> Vec<&'a str> {
    let parties = [&entry.actor, &entry.target].into_iter().flatten();
    parties
        .filter_map(|party| party.id.as_deref())
        .filter(|id| !id.is_empty() && !is_pseudonym(id))
        .filter(|id| !meta.pseudonymize.iter().any(|renamed| renamed == id))
        .collect()
}

/// The identifiers the bot gives to who it renamed: `pseudo:A` in the logs, a number of
/// 19 digits in the messages.
fn is_pseudonym(id: &str) -> bool {
    id.starts_with("pseudo:") || (id.len() == 19 && id.starts_with("99000000000000"))
}
