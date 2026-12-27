//! The text of a page of the website: a name, a title, sections and questions,
//! in French and in English.
use runique::prelude::serde_json::Value;
use runique::prelude::*;
use runique::translation::{t, tf};

use base_writing::sent_values::{cut_text, text};

const LONGEST_NAME: usize = 60;
const MOST_SECTIONS: usize = 12;
const MOST_POINTS: usize = 15;
const MOST_QUESTIONS: usize = 15;

#[derive(Serialize)]
pub struct Section {
    h2: String,
    body: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    points: Vec<String>,
}

#[derive(Serialize)]
pub struct Question {
    q: String,
    a: String,
}

#[derive(Serialize)]
pub struct Text {
    pub name: String,
    title: String,
    description: String,
    h1: String,
    lead: String,
    sections: Vec<Section>,
    faq: Vec<Question>,
}

#[derive(Serialize)]
pub struct Content {
    pub fr: Text,
    pub en: Text,
}

/// The text under `field`, cut to its limit rather than refused.
fn field(source: &Value, field: &str, longest: usize) -> String {
    cut_text(text(source.get(field)), longest).to_string()
}

/// A page's name, as [`Content::read`] reads it.
pub fn name_in(sent: Option<&Value>) -> String {
    cut_text(text(sent), LONGEST_NAME).to_string()
}

/// The first `most` elements under `field` that `read` makes something of.
fn list<T>(source: &Value, field: &str, most: usize, read: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    let sent = source.get(field).and_then(Value::as_array);
    let sent = sent.into_iter().flatten().take(most);
    sent.filter_map(read).collect()
}

/// The texts under `field`, without the empty ones.
pub fn texts(source: &Value, field: &str, most: usize, longest: usize) -> Vec<String> {
    list(source, field, most, |sent| {
        let kept = cut_text(text(Some(sent)), longest);
        (!kept.is_empty()).then(|| kept.to_string())
    })
}

impl Text {
    fn read(source: &Value) -> Self {
        Self {
            name: name_in(source.get("name")),
            title: field(source, "title", 90),
            description: field(source, "description", 220),
            h1: field(source, "h1", 140),
            lead: field(source, "lead", 800),
            sections: list(source, "sections", MOST_SECTIONS, |sent| {
                let section = Section {
                    h2: field(sent, "h2", 140),
                    body: field(sent, "body", 3000),
                    points: texts(sent, "points", MOST_POINTS, 400),
                };
                let says_something = !section.h2.is_empty()
                    || !section.body.is_empty()
                    || !section.points.is_empty();
                says_something.then_some(section)
            }),
            faq: list(source, "faq", MOST_QUESTIONS, |sent| {
                let question = Question {
                    q: field(sent, "q", 240),
                    a: field(sent, "a", 2000),
                };
                (!question.q.is_empty() || !question.a.is_empty()).then_some(question)
            }),
        }
    }

    /// The names of the texts that say what this one lacks to be published.
    fn missing(&self) -> Vec<&'static str> {
        let is_whole = |section: &Section| !section.h2.is_empty() && !section.body.is_empty();
        let lacks = [
            (self.name.is_empty(), "api.feature_page_lacks_name"),
            (self.title.is_empty(), "api.feature_page_lacks_title"),
            (
                self.description.is_empty(),
                "api.feature_page_lacks_description",
            ),
            (self.h1.is_empty(), "api.feature_page_lacks_h1"),
            (self.lead.is_empty(), "api.feature_page_lacks_lead"),
            (
                !self.sections.iter().any(is_whole),
                "api.feature_page_lacks_section",
            ),
            (
                !self.sections.iter().all(is_whole),
                "api.feature_page_unfinished_section",
            ),
            (
                self.faq
                    .iter()
                    .any(|question| question.q.is_empty() || question.a.is_empty()),
                "api.feature_page_unfinished_question",
            ),
        ];
        let lacks = lacks.into_iter().filter(|(is_missing, _)| *is_missing);
        lacks.map(|(_, what)| what).collect()
    }
}

impl Content {
    /// What `source` holds of a page, whatever it is.
    pub fn read(source: &Value) -> Self {
        Self {
            fr: Text::read(source.get("fr").unwrap_or(&Value::Null)),
            en: Text::read(source.get("en").unwrap_or(&Value::Null)),
        }
    }

    pub fn is_complete(&self) -> bool {
        self.fr.missing().is_empty() && self.en.missing().is_empty()
    }

    /// What keeps the page from being published, to be read by whoever writes
    /// it; empty when nothing does.
    pub fn missing(&self) -> Vec<String> {
        [
            (&self.fr, "api.feature_page_french"),
            (&self.en, "api.feature_page_english"),
        ]
        .into_iter()
        .flat_map(|(text, language)| {
            let language = t(language);
            let missing = text.missing().into_iter();
            missing.map(move |what| tf(what, &[&language]))
        })
        .collect()
    }
}
