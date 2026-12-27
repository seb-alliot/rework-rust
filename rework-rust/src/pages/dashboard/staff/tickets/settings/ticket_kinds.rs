//! The kinds of tickets, their profiles and the questions they ask.
use std::borrow::Cow;

use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{
    choices::{Field, Fields, Lists, Picks, is_gone, objects, picked_choices, string, strings},
    questions::{Question, questions_of},
};
use base_security::crypto::{hex, random_bytes};
use tools::writing::translated_texts::{text, text_with};

/// A line of the profiles the staff answers under.
#[derive(Serialize)]
pub struct Profile<'a> {
    /// Its number among the lines of the form.
    pub(super) at: usize,
    pub(super) id: Cow<'a, str>,
    pub(super) name: &'a str,
    pub(super) avatar_url: &'a str,
}

/// A kind of ticket, its own button of the panel.
#[derive(Serialize)]
pub struct Kind<'a> {
    /// Its number among the lines of the form.
    at: usize,
    /// Just asked for: its window opens.
    pub(super) is_new: bool,
    values: Fields<'a>,
    picks: Picks<'a>,
    missing: Vec<&'static str>,
    questions: Vec<Question<'a>>,
}

/// The fields of a kind.
#[derive(Clone, Copy)]
pub(super) enum Saved<'a> {
    Own(&'a Map<String, Value>),
    /// The one kind there was, among the former settings.
    Former(&'a Map<String, Value>),
}

impl<'a> Saved<'a> {
    fn get(self, name: &str) -> Option<&'a Value> {
        match self {
            Self::Own(kind) => kind.get(name),
            Self::Former(config) => config.get(match name {
                "id" => "ticketTypeId",
                "label" => "ticketEmbedButtonText",
                "description" => "ticketEmbedDesc",
                "categoryId" => "ticketCategoryId",
                _ => return None,
            }),
        }
    }

    fn string(self, name: &str) -> &'a str {
        self.get(name).and_then(Value::as_str).unwrap_or_default()
    }

    fn strings(self, name: &str) -> Vec<&'a str> {
        match self {
            Self::Own(kind) => strings(kind, name),
            Self::Former(_) => Vec::new(),
        }
    }
}

/// As the bot keeps them; without any, one made of the former settings.
pub(super) fn kinds_of<'a>(config: &'a Map<String, Value>, lists: Lists<'a>) -> Vec<Kind<'a>> {
    let kinds: Vec<_> = objects(config, "ticketTypes")
        .enumerate()
        .map(|(at, kind)| Kind::of(at, Saved::Own(kind), lists))
        .collect();
    if kinds.is_empty() {
        vec![Kind::of(0, Saved::Former(config), lists)]
    } else {
        kinds
    }
}

/// The first `longest` letters of `text`.
fn cut(text: &str, longest: usize) -> &str {
    let end = text.char_indices().nth(longest);
    end.map_or(text, |(end, _)| &text[..end])
}

/// What a kind or a profile is known by, for one that has none yet.
pub(super) fn new_id<const N: usize>() -> String {
    random_bytes::<N>().map_or_else(String::new, |bytes| hex(&bytes))
}

fn default_label(place: usize) -> String {
    text_with(
        "e1_tickets_default_ticket_label",
        &[("index", &place.to_string())],
    )
}

/// One more kind, the `place`th, in the category `category_id` of the settings.
pub fn new_kind(place: usize, category_id: &str) -> Map<String, Value> {
    Map::from_iter([
        ("label".into(), Value::from(default_label(place))),
        ("categoryId".into(), Value::from(category_id)),
    ])
}

/// The same kind as `sent`, under a name that says so.
pub fn copy_of(mut sent: Map<String, Value>) -> Map<String, Value> {
    let suffix = text("tkc2_type_copy_suffix");
    let label = format!("{} {suffix}", string(&sent, "label"));
    sent.insert("label".into(), Value::from(cut(label.trim(), 80)));
    sent.remove("id");
    sent
}

impl Profile<'_> {
    pub fn new(at: usize) -> Self {
        Self {
            at,
            id: new_id::<6>().into(),
            name: "",
            avatar_url: "",
        }
    }
}

/// `text`, or `usual` when it is none of `known`.
fn known_or<'a>(text: &'a str, known: &[&str], usual: &'a str) -> Field<'a> {
    if known.contains(&text) { text } else { usual }.into()
}

/// What a kind says of itself, or what it is at first.
fn values_of(at: usize, saved: Saved<'_>) -> Fields<'_> {
    let trimmed = |name: &str| saved.string(name).trim();
    let id = trimmed("id");
    let label = cut(trimmed("label"), 80);
    let emoji = cut(trimmed("emoji"), 64);
    let mode = saved.string("mode");
    let style = saved.string("buttonStyle");
    let mut values: Fields = HashMap::from([
        (
            "id",
            if id.is_empty() {
                Field::Text(new_id::<16>().into())
            } else {
                id.into()
            },
        ),
        (
            "label",
            if label.is_empty() {
                Field::Text(default_label(at + 1).into())
            } else {
                label.into()
            },
        ),
        ("description", cut(trimmed("description"), 200).into()),
        ("emoji", if emoji.is_empty() { "📩" } else { emoji }.into()),
        (
            "buttonStyle",
            known_or(style, &["SECONDARY", "SUCCESS", "DANGER"], "PRIMARY"),
        ),
        ("mode", known_or(mode, &["CHANNEL", "DM", "THREAD"], "")),
    ]);
    let texts = [
        "welcomeTitle",
        "welcomeDesc",
        "embedColor",
        "embedThumbnail",
        "embedImage",
        "embedFooter",
        "panelTitle",
        "panelDesc",
    ];
    values.extend(texts.map(|name| (name, saved.string(name).into())));
    let is_on = |name: &str| saved.get(name).and_then(Value::as_bool);
    values.extend(
        ["anonymous", "staffServerRelay", "staffServerChannel"]
            .map(|name| (name, Field::Switch(is_on(name).unwrap_or_default()))),
    );
    values.extend(
        ["formEnabled", "webEnabled"].map(|name| (name, Field::Switch(is_on(name) != Some(false)))),
    );
    // Sent as JSON: `null` follows the server.
    values.extend(["lockUntilClaim", "requireApproval"].map(|name| {
        let shown = match is_on(name) {
            Some(true) => "true",
            Some(false) => "false",
            None => "null",
        };
        (name, shown.into())
    }));
    let quotas = [
        "quotaOpenMax",
        "quotaCooldownMinutes",
        "quotaPeriodMax",
        "quotaReopenMax",
    ];
    values.extend(quotas.map(|name| {
        let number = saved.get(name).and_then(Value::as_f64);
        let shown = number.map(|number| number.to_string()).unwrap_or_default();
        (name, Field::Text(shown.into()))
    }));
    values
}

impl<'a> Kind<'a> {
    /// The line `at` of the kinds, as `saved` in it.
    pub(super) fn of(at: usize, saved: Saved<'a>, lists: Lists<'a>) -> Self {
        let mut values = values_of(at, saved);
        let mut picks = HashMap::new();
        let mut missing = Vec::new();
        for (name, list) in [
            ("categoryId", lists.categories),
            ("panelChannelId", lists.channels),
            ("staffServerCategoryId", lists.staff_categories),
        ] {
            let id = saved.string(name);
            if is_gone(id, list) {
                missing.push(name);
            }
            picks.insert(name, picked_choices(&[id], list));
            values.insert(name, id.into());
        }
        let mut staff = saved.strings("staffRoleIds");
        let first = saved.string("staffRoleId");
        if staff.is_empty() && !first.is_empty() {
            staff.push(first);
        }
        let of = |name| (name, saved.strings(name));
        for (name, ids) in [
            ("staffRoleIds", staff),
            of("supervisorRoleIds"),
            of("pingRoleIds"),
            of("openerRoleIds"),
        ] {
            picks.insert(name, picked_choices(&ids, lists.roles));
            values.insert(name, Field::Ids(ids));
        }
        Self {
            at,
            is_new: false,
            values,
            picks,
            missing,
            questions: match saved {
                Saved::Own(kind) => questions_of(at, kind),
                Saved::Former(_) => Vec::new(),
            },
        }
    }
}
