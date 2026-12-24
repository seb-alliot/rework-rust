//! The people the cell follows, one page each: who has a file of notes, cases,
//! or both. A file is read one person at a time, since the bot writes down who
//! opened which. A report without anyone named stays with the cases.
use chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    cases::case_list::{Tag, tags_of},
    saved::{CaseHeader, Customization, Profile, ProfileHeader, ProfileNote},
};
use pages_core::dashboard::shared::writing::translated_texts::{day, text, text_with};

/// As `wb_people` of `components/wellbeing/people.html` takes it.
#[derive(Serialize)]
pub struct People {
    title: String,
    people: Vec<Person>,
    /// The cell's tags, to keep the people who carry one.
    tags: Vec<Tag>,
    /// The line of someone whose file starts with a first note.
    blank: Person,
    /// Whose file opens on arrival.
    asked: Option<String>,
}

#[derive(Serialize)]
struct Person {
    id: String,
    name: String,
    tags: Vec<Tag>,
    /// Their ids, a space between two, for the script.
    tag_ids: String,
    notes: String,
    cases: String,
    /// When the next of their notes is erased.
    expiry: Option<String>,
    /// Said of who left the server.
    left: Option<String>,
    #[serde(skip)]
    is_followed: bool,
}

fn counted_notes(count: usize) -> String {
    text_with("wb_profiles_count", &[("count", &count.to_string())])
}

fn counted_cases(count: usize) -> String {
    text_with("wb_people_cases", &[("count", &count.to_string())])
}

fn next_erased(date: Option<&DateTime<Utc>>, zone: &Tz) -> Option<String> {
    date.map(|date| text_with("wb_profiles_next_expiry", &[("date", &day(date, zone))]))
}

impl People {
    /// One name each: the one of their file, which the bot keeps up to date,
    /// else the one of their latest case. Who has a case followed comes first.
    pub fn of(
        profiles: &[ProfileHeader],
        cases: &[CaseHeader],
        custom: &Customization,
        zone: &Tz,
        asked: Option<&str>,
    ) -> Self {
        let person = |id: &str,
                      name: &str,
                      tag_ids: &[String],
                      notes: usize,
                      expiry: Option<String>,
                      has_left: bool| {
            let active = cases
                .iter()
                .filter(|case| case.subject_user_id.as_deref() == Some(id) && !case.is_closed())
                .count();
            Person {
                id: id.to_string(),
                name: name.to_string(),
                tags: tags_of(custom, tag_ids),
                tag_ids: tag_ids.join(" "),
                notes: counted_notes(notes),
                cases: counted_cases(active),
                expiry,
                left: has_left.then(|| text("wb_profiles_left")),
                is_followed: active > 0,
            }
        };
        let mut people: Vec<Person> = profiles
            .iter()
            .map(|profile| {
                person(
                    &profile.subject_user_id,
                    &profile.subject_name,
                    &profile.tag_ids,
                    profile.note_count,
                    next_erased(profile.next_expiry.as_ref(), zone),
                    profile.subject_left_at.is_some(),
                )
            })
            .collect();
        let mut without_file: Vec<&CaseHeader> = Vec::new();
        for case in cases {
            let Some(id) = case.subject_user_id.as_deref() else {
                continue;
            };
            if profiles.iter().any(|profile| profile.subject_user_id == id) {
                continue;
            }
            match without_file
                .iter_mut()
                .find(|named| named.subject_user_id.as_deref() == Some(id))
            {
                Some(named) if case.updated_at >= named.updated_at => *named = case,
                Some(_) => {}
                None => without_file.push(case),
            }
        }
        people.extend(without_file.into_iter().map(|case| {
            let id = case.subject_user_id.as_deref().unwrap_or_default();
            person(id, &case.subject_name, &[], 0, None, false)
        }));
        people.sort_by_cached_key(|person| (!person.is_followed, person.name.to_lowercase()));
        Self {
            title: text_with("wb_profiles_title", &[("count", &people.len().to_string())]),
            people,
            tags: tags_of_all(custom),
            blank: Person {
                id: String::new(),
                name: String::new(),
                tags: Vec::new(),
                tag_ids: String::new(),
                notes: counted_notes(0),
                cases: counted_cases(0),
                expiry: None,
                left: None,
                is_followed: false,
            },
            asked: asked.map(str::to_string),
        }
    }
}

fn tags_of_all(custom: &Customization) -> Vec<Tag> {
    custom
        .tags
        .iter()
        .map(|tag| Tag {
            id: tag.id.clone(),
            label: tag.label.clone(),
        })
        .collect()
}

/// The file of someone, as `pages/dashboard/staff/wellbeing_profile.html`
/// shows it.
#[derive(Serialize)]
pub struct PersonFile {
    id: String,
    name: String,
    /// The viewer's own: the bot keeps it from them, the page says so first.
    is_self: bool,
    /// When they left the server, and what it does to their notes.
    left: Option<String>,
    /// `false` until a first note is written.
    has_profile: bool,
    tags: Vec<PickedTag>,
    notes: Vec<Kept>,
    /// For their line of the list.
    counted: String,
    next_erased: String,
    templates: Vec<Template>,
}

#[derive(Serialize)]
struct PickedTag {
    id: String,
    label: String,
    is_picked: bool,
}

#[derive(Serialize)]
struct Kept {
    id: String,
    /// Who wrote it, when, and when it is erased.
    said: String,
    content: String,
    is_sensitive: bool,
    /// Who kept it longer, when and why.
    extended: Option<String>,
    may_delete: bool,
}

/// A text the cell starts a note from.
#[derive(Serialize)]
struct Template {
    label: String,
    text: String,
}

impl PersonFile {
    /// `name`: the one the server gives them, for who has no file yet.
    pub fn of(
        id: &str,
        name: Option<&str>,
        profile: Option<&Profile>,
        custom: &Customization,
        viewer: &str,
        zone: &Tz,
    ) -> Self {
        let notes = profile.map_or(&[][..], |profile| &profile.notes[..]);
        let put = profile.map_or(&[][..], |profile| &profile.tag_ids[..]);
        Self {
            id: id.to_string(),
            name: profile
                .map(|profile| profile.subject_name.as_str())
                .or(name)
                .unwrap_or(id)
                .to_string(),
            is_self: id == viewer,
            left: profile
                .and_then(|profile| profile.subject_left_at)
                .map(|date| text_with("wb_profiles_left_hint", &[("date", &day(&date, zone))])),
            has_profile: profile.is_some(),
            tags: custom
                .tags
                .iter()
                .map(|tag| PickedTag {
                    id: tag.id.clone(),
                    label: tag.label.clone(),
                    is_picked: put.contains(&tag.id),
                })
                .collect(),
            counted: counted_notes(notes.len()),
            next_erased: next_erased(notes.iter().map(|note| &note.expires_at).min(), zone)
                .unwrap_or_default(),
            notes: notes
                .iter()
                .map(|note| shown_note(note, viewer, zone))
                .collect(),
            templates: custom
                .note_templates
                .iter()
                .map(|template| Template {
                    label: template.label.clone(),
                    text: template.text.clone(),
                })
                .collect(),
        }
    }
}

fn shown_note(note: &ProfileNote, viewer: &str, zone: &Tz) -> Kept {
    let erased = text_with(
        "wb_profiles_note_expiry",
        &[("date", &day(&note.expires_at, zone))],
    );
    Kept {
        id: note.id.clone(),
        said: format!(
            "{} · {} · {erased}",
            note.author_name,
            day(&note.created_at, zone)
        ),
        content: note.content.clone(),
        is_sensitive: note.sensitive,
        extended: note
            .extended_at
            .zip(note.extended_reason.as_deref())
            .filter(|(_, reason)| !reason.is_empty())
            .map(|(date, reason)| {
                text_with(
                    "wb_profiles_note_extended",
                    &[
                        ("name", note.extended_by_name.as_deref().unwrap_or_default()),
                        ("date", &day(&date, zone)),
                        ("reason", reason),
                    ],
                )
            }),
        may_delete: note.author_id == viewer,
    }
}
