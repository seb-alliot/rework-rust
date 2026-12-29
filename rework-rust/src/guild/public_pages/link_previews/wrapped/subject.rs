//! What a preview may tell of a Wrapped: figures and their names, never what
//! was written nor who else is in it.
use runique::{prelude::serde_json::Value, translation::Lang};

use super::{super::page::filled, LAYOUT, shared_page::clipped};
use base_writing::{format::grouped_number, sent_values::date_in};
use guild_core::user::wrapped::YEAR;

/// The bot's violet, for a member and for nobody; its green for a server.
const VIOLET: (&str, u32) = ("#a78bfa", 0x00a7_8bfa);
const GREEN: (&str, u32) = ("#34d399", 0x0034_d399);
/// What would break the text of a preview, which Discord reads as Markdown.
const MARKDOWN: &[char] = &[
    '\\', '*', '_', '~', '`', '|', '>', '#', '[', ']', '(', ')', '<',
];

pub enum Kind {
    Member,
    Server,
    Nobody,
}

/// A number and its name.
pub struct Figure {
    value: String,
    label: String,
}

pub struct Subject {
    pub kind: Kind,
    pub lang: Lang,
    /// Changes when the Wrapped is computed again.
    pub version: String,
    /// The member or the server.
    name: String,
    pub guild_name: Option<String>,
    headline: Option<Figure>,
    pub summary: String,
    pub figures: Vec<Figure>,
}

/// The data of the slide `id`.
fn slide<'a>(snapshot: &'a Value, id: &str) -> Option<&'a Value> {
    let slides = snapshot.get("slides")?.as_array()?;
    let slide = slides
        .iter()
        .find(|slide| slide.get("id").and_then(Value::as_str) == Some(id))?;
    slide.get("data")
}

fn number(data: &Value, key: &str) -> f64 {
    data.get(key).and_then(Value::as_f64).unwrap_or_default()
}

fn text<'a>(snapshot: &'a Value, path: &str) -> Option<&'a str> {
    snapshot.pointer(path).and_then(Value::as_str)
}

fn said(lang: Lang, key: &str) -> String {
    lang.get(&format!("api.{key}")).to_string()
}

/// Rounded as JavaScript does, with plain spaces: the pictures of the bot
/// have no thin one, and the page says the same numbers.
fn shown(number: f64, lang: Lang) -> String {
    let rounded = (number + 0.5).floor() as i64;
    grouped_number(rounded, lang.code()).replace('\u{202f}', " ")
}

fn version(tag: &str, snapshot: &Value, lang: Lang) -> String {
    let meta = |key: &str| snapshot.get("meta").and_then(|meta| meta.get(key));
    let layout = meta("schemaVersion")
        .and_then(Value::as_i64)
        .unwrap_or_default();
    let computed_at = meta("computedAt")
        .and_then(Value::as_str)
        .and_then(date_in)
        .map_or(0, |date| date.and_utc().timestamp_millis());
    format!("{tag}-{layout}-{computed_at}{}", ending(lang))
}

/// The version of a picture in French says no language.
fn ending(lang: Lang) -> &'static str {
    if lang.code() == "fr" { "" } else { "-en" }
}

/// `text` without what Discord reads as Markdown, its spaces made one.
pub fn plain(text: &str) -> String {
    let text = text.replace(MARKDOWN, "");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Subject {
    /// What a private, a taken back and an unknown link all show.
    pub fn nobody(lang: Lang) -> Self {
        Self {
            kind: Kind::Nobody,
            lang,
            version: format!("generic-{}{}", LAYOUT, ending(lang)),
            name: String::new(),
            guild_name: None,
            headline: None,
            summary: said(lang, "wrapped_share_private"),
            figures: Vec::new(),
        }
    }

    pub fn member(snapshot: &Value, lang: Lang) -> Self {
        let figure = |value: String, label| Figure {
            value,
            label: said(lang, label),
        };
        let messages = slide(snapshot, "messages")
            .map(|data| (number(data, "total"), number(data, "topPercent")));
        let hours = slide(snapshot, "voice").map(|data| number(data, "hours"));
        let hours = hours.map(|hours| format!("{} h", shown(hours, lang)));
        let headline = match (messages, &hours) {
            (Some((total, top)), _) => {
                let label = said(lang, "wrapped_share_headline");
                Some(Figure {
                    value: shown(total, lang),
                    label: filled(&label, &[("top", shown(top, lang).as_str())]),
                })
            }
            (None, Some(hours)) => Some(figure(hours.clone(), "wrapped_share_voice")),
            (None, None) => None,
        };
        let told = [
            messages.map(|(total, _)| figure(shown(total, lang), "wrapped_share_messages")),
            hours.map(|hours| figure(hours, "wrapped_share_voice")),
        ];
        let archetype = text(snapshot, "/archetype/id").unwrap_or("habitue");
        let archetype = said(lang, &format!("wrapped_type_{archetype}"));
        let archetype = if lang.code() == "fr" {
            archetype.to_lowercase()
        } else {
            archetype
        };
        let end = filled(
            &said(lang, "wrapped_share_archetype"),
            &[("label", archetype.as_str())],
        );
        let name = text(snapshot, "/subject/displayName")
            .map_or_else(|| said(lang, "wrapped_share_member"), str::to_string);
        Self {
            kind: Kind::Member,
            lang,
            version: version("m", snapshot, lang),
            name,
            guild_name: guild_name(snapshot),
            headline,
            summary: summary(told.into_iter().flatten(), &end),
            figures: Vec::new(),
        }
    }

    pub fn server(snapshot: &Value, lang: Lang) -> Self {
        let figure = move |value: String, label| Figure {
            value,
            label: said(lang, label),
        };
        // A figure at zero isn't worth a place.
        let above_zero = |number: f64| (number + 0.5).floor() != 0.0;
        let of = |id, key| slide(snapshot, id).map(|data| number(data, key));
        let messages = of("activity", "messages");
        let hours = of("activity", "voiceHours");
        let events = of("eventsGiveaways", "events");
        let in_hours =
            |hours: f64| figure(format!("{} h", shown(hours, lang)), "wrapped_share_voice");
        let counted =
            |label: &'static str| move |number: f64| (number, figure(shown(number, lang), label));
        let figures: Vec<Figure> = [
            messages.map(counted("wrapped_share_messages")),
            hours.map(|hours| (hours, in_hours(hours))),
            of("intro", "members").map(counted("wrapped_share_members")),
            events.map(counted("wrapped_share_events")),
            of("recordDay", "messages").map(counted("wrapped_share_one_day")),
            of("reactions", "total").map(counted("wrapped_share_reactions")),
        ]
        .into_iter()
        .flatten()
        .filter(|(number, _)| above_zero(*number))
        .map(|(_, figure)| figure)
        .collect();
        let headline = match messages.filter(|messages| *messages > 0.0) {
            Some(messages) => Some(figure(shown(messages, lang), "wrapped_share_messages_year")),
            None => figures.first().map(|first| Figure {
                value: first.value.clone(),
                label: first.label.clone(),
            }),
        };
        let told = [
            messages.map(|messages| figure(shown(messages, lang), "wrapped_share_messages")),
            hours.map(in_hours),
            events
                .filter(|events| *events > 0.0)
                .map(|events| figure(shown(events, lang), "wrapped_share_events")),
        ];
        let guild_name = guild_name(snapshot);
        Self {
            kind: Kind::Server,
            lang,
            version: version("s", snapshot, lang),
            name: guild_name.clone().unwrap_or_default(),
            guild_name,
            headline,
            summary: summary(
                told.into_iter().flatten(),
                &said(lang, "wrapped_share_relive"),
            ),
            figures,
        }
    }

    pub fn said(&self, key: &str) -> String {
        said(self.lang, key)
    }

    /// Its title, within `longest` bytes.
    pub fn heading(&self, longest: usize) -> String {
        let key = match self.kind {
            Kind::Member => "wrapped_share_title_member",
            Kind::Server => "wrapped_share_title_server",
            Kind::Nobody => return format!("Kotbo Wrapped {YEAR}"),
        };
        let year = YEAR.to_string();
        let values = [("name", self.name.as_str()), ("year", year.as_str())];
        clipped(&plain(&filled(&self.said(key), &values)), longest)
    }

    /// What its pictures show, for who can't see them.
    pub fn picture_text(&self, longest_title: usize) -> String {
        let heading = self.heading(longest_title);
        match (&self.kind, &self.headline) {
            (Kind::Nobody, _) => heading,
            (_, Some(Figure { value, label })) => format!("{heading} : {value} {label}"),
            (_, None) => format!("{heading} : {}", self.said("wrapped_share_year")),
        }
    }

    fn colour(&self) -> (&'static str, u32) {
        match self.kind {
            Kind::Server => GREEN,
            Kind::Member | Kind::Nobody => VIOLET,
        }
    }

    pub fn accent(&self) -> &'static str {
        self.colour().0
    }

    pub fn accent_number(&self) -> u32 {
        self.colour().1
    }
}

fn guild_name(snapshot: &Value) -> Option<String> {
    let name = text(snapshot, "/guild/name").filter(|name| !name.is_empty());
    name.map(str::to_string)
}

/// `1 204 messages, 36 h de vocal. ` and `end`.
fn summary(told: impl Iterator<Item = Figure>, end: &str) -> String {
    let told: Vec<String> = told
        .map(|Figure { value, label }| format!("{value} {label}"))
        .collect();
    if told.is_empty() {
        end.to_string()
    } else {
        format!("{}. {end}", told.join(", "))
    }
}
