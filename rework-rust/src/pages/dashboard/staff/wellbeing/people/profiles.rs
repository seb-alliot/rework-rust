//! The people the cell follows, one page each: who has a file of notes, cases,
//! or both. A file is read one person at a time, since its route writes down who
//! opened which. A report without anyone named stays with the cases.
use runique::chrono_tz::Tz;
use runique::prelude::*;
use std::collections::{HashSet, hash_map::Entry};

use crate::{
    cases::{
        case_file::{PickedTag, picked_tags},
        case_list::tags_of,
    },
    saved::{CaseHeader, Customization, Named, NoteTemplate, Profile, ProfileHeader, ProfileNote},
};
use tools::writing::translated_texts::{day, text, text_with};

/// As `wb_people` of `components/wellbeing/people.html` takes it.
#[derive(Serialize)]
pub struct People<'a> {
    title: String,
    people: Vec<Person<'a>>,
    /// The cell's tags, to keep the people who carry one.
    tags: &'a [Named],
    /// The line of someone whose file starts with a first note.
    blank: Person<'a>,
    /// Whose file opens on arrival.
    asked: Option<&'a str>,
}

#[derive(Serialize)]
struct Person<'a> {
    id: &'a str,
    name: &'a str,
    tags: Vec<&'a Named>,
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

/// How many cases not closed are about each member, and the latest one about each,
/// in the order the members are met.
fn by_subject(cases: &[CaseHeader]) -> (HashMap<&str, usize>, Vec<(&str, &CaseHeader)>) {
    let mut active: HashMap<&str, usize> = HashMap::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    let mut latest: Vec<(&str, &CaseHeader)> = Vec::new();
    for case in cases {
        let Some(id) = case.subject_user_id.as_deref() else {
            continue;
        };
        if !case.is_closed() {
            *active.entry(id).or_default() += 1;
        }
        match places.entry(id) {
            Entry::Occupied(place) => {
                let kept = &mut latest[*place.get()].1;
                if case.updated_at >= kept.updated_at {
                    *kept = case;
                }
            }
            Entry::Vacant(place) => {
                place.insert(latest.len());
                latest.push((id, case));
            }
        }
    }
    (active, latest)
}

impl<'a> People<'a> {
    /// One name each: the one of their file, which the bot keeps up to date,
    /// else the one of their latest case. Who has a case followed comes first.
    pub fn of(
        profiles: &'a [ProfileHeader],
        cases: &'a [CaseHeader],
        custom: &'a Customization,
        zone: &Tz,
        asked: Option<&'a str>,
    ) -> Self {
        let (active, latest) = by_subject(cases);
        let with_file: HashSet<&str> = profiles
            .iter()
            .map(|profile| profile.subject_user_id.as_str())
            .collect();
        let active_about = |id: &str| active.get(id).copied().unwrap_or_default();
        let filed = profiles.iter().map(|profile| Person {
            tags: tags_of(custom, &profile.tag_ids).collect(),
            tag_ids: profile.tag_ids.join(" "),
            expiry: next_erased(profile.next_expiry.as_ref(), zone),
            left: profile
                .subject_left_at
                .is_some()
                .then(|| text("wb_profiles_left")),
            ..Person::of(
                &profile.subject_user_id,
                &profile.subject_name,
                profile.note_count,
                active_about(&profile.subject_user_id),
            )
        });
        let others = latest
            .into_iter()
            .filter(|(id, _)| !with_file.contains(id))
            .map(|(id, case)| Person::of(id, &case.subject_name, 0, active_about(id)));
        let mut people: Vec<Person> = filed.chain(others).collect();
        people.sort_by_cached_key(|person| (!person.is_followed, person.name.to_lowercase()));
        Self {
            title: text_with("wb_profiles_title", &[("count", &people.len().to_string())]),
            people,
            tags: &custom.tags,
            blank: Person::of("", "", 0, 0),
            asked,
        }
    }
}

impl<'a> Person<'a> {
    /// Someone with `notes` and `active` cases, and nothing else of a file.
    fn of(id: &'a str, name: &'a str, notes: usize, active: usize) -> Self {
        Self {
            id,
            name,
            tags: Vec::new(),
            tag_ids: String::new(),
            notes: counted_notes(notes),
            cases: counted_cases(active),
            expiry: None,
            left: None,
            is_followed: active > 0,
        }
    }
}

/// The file of someone, as `pages/dashboard/staff/wellbeing_profile.html`
/// shows it.
#[derive(Serialize)]
pub struct PersonFile<'a> {
    id: &'a str,
    name: &'a str,
    /// The viewer's own: it is kept from them, the page says so first.
    is_self: bool,
    /// When they left the server, and what it does to their notes.
    left: Option<String>,
    /// `false` until a first note is written.
    has_profile: bool,
    tags: Vec<PickedTag<'a>>,
    notes: Vec<Kept<'a>>,
    /// For their line of the list.
    counted: String,
    next_erased: String,
    templates: &'a [NoteTemplate],
}

#[derive(Serialize)]
struct Kept<'a> {
    id: &'a str,
    /// Who wrote it, when, and when it is erased.
    said: String,
    content: &'a str,
    is_sensitive: bool,
    /// Who kept it longer, when and why.
    extended: Option<String>,
    may_delete: bool,
}

impl<'a> PersonFile<'a> {
    /// `name`: the one the server gives them, for who has no file yet.
    pub fn of(
        id: &'a str,
        name: Option<&'a str>,
        profile: Option<&'a Profile>,
        custom: &'a Customization,
        viewer: &str,
        zone: &Tz,
    ) -> Self {
        let notes = profile.map_or(&[][..], |profile| &profile.notes[..]);
        let put = profile.map_or(&[][..], |profile| &profile.tag_ids[..]);
        Self {
            id,
            name: profile
                .map(|profile| profile.subject_name.as_str())
                .or(name)
                .unwrap_or(id),
            is_self: id == viewer,
            left: profile
                .and_then(|profile| profile.subject_left_at)
                .map(|date| text_with("wb_profiles_left_hint", &[("date", &day(&date, zone))])),
            has_profile: profile.is_some(),
            tags: picked_tags(custom, put),
            counted: counted_notes(notes.len()),
            next_erased: next_erased(notes.iter().map(|note| &note.expires_at).min(), zone)
                .unwrap_or_default(),
            notes: notes
                .iter()
                .map(|note| shown_note(note, viewer, zone))
                .collect(),
            templates: &custom.note_templates,
        }
    }
}

fn shown_note<'a>(note: &'a ProfileNote, viewer: &str, zone: &Tz) -> Kept<'a> {
    let erased = text_with(
        "wb_profiles_note_expiry",
        &[("date", &day(&note.expires_at, zone))],
    );
    Kept {
        id: &note.id,
        said: format!(
            "{} · {} · {erased}",
            note.author_name,
            day(&note.created_at, zone)
        ),
        content: &note.content,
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
