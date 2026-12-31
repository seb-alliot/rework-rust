//! How the thread of a message is named.
use runique::{
    chrono::TimeZone,
    chrono_tz::Europe::Paris,
    prelude::{LazyLock, NaiveDateTime, Regex, serde_json::Value},
    regex::Captures,
    translation::Lang,
};

use super::{
    Configuration, Facts, LONGEST_TEXT, pattern,
    spaces::{CLASS, collapsed},
};
use crate::threads::auto_threads::sent_configuration::{CUSTOM, PATTERN};
use base_writing::{
    format::is_script_space,
    sent_values::{cut_text, length},
    staff_patterns::Pattern,
};

const LONGEST_NAME: usize = 100;
/// How much of the message stands after the name of its author.
const LONGEST_EXTRACT: usize = 40;
/// For who has no name at all.
const UNNAMED: &str = "Discussion";

/// What starts a title, a quote or a list.
static HEAD: LazyLock<Regex> = LazyLock::new(|| {
    let head = format!(r"^{CLASS}*(?:\#{{1,3}}{CLASS}+|>{CLASS}*|[-*]{CLASS}+|[0-9]+\.{CLASS}+)");
    Regex::new(&head).expect("the pattern of what starts a line is a valid one")
});

static PLACE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{([0-9A-Za-z_]+)\}").expect("the pattern of a place to fill is a valid one")
});

pub enum Naming {
    FirstLine,
    Author,
    AuthorAndFirstLine,
    Date,
    /// The first rule that finds a name gives it.
    Custom(Vec<Rule>),
}

pub enum Rule {
    Template(String),
    FirstLine,
    EmbedTitle,
    /// `None` for a pattern that can't be tried.
    Found(Option<Pattern>),
}

/// The message to name, with what isn't read from it.
struct Named<'a> {
    facts: &'a Facts,
    number: i32,
}

impl Naming {
    pub fn of(chosen: &Configuration) -> Self {
        match chosen.naming_mode.as_str() {
            "author" => Self::Author,
            "author_first_line" => Self::AuthorAndFirstLine,
            "date" => Self::Date,
            CUSTOM => Self::Custom(chosen.naming_rules.iter().map(Rule::of).collect()),
            _ => Self::FirstLine,
        }
    }

    /// The name of the author when nothing else gives one.
    pub fn name_of(&self, facts: &Facts, lang: Lang, number: i32) -> String {
        let author = [&facts.author_name, &facts.author_username];
        let author = author.into_iter().find(|name| !name.is_empty());
        let author = author.map_or(UNNAMED, String::as_str);
        let first_line = || first_line(&facts.content).or_else(|| said(&facts.embed_title));
        let name = match self {
            Self::FirstLine => first_line(),
            Self::Author => None,
            Self::AuthorAndFirstLine => {
                let start = match lang {
                    Lang::Fr => format!("Fil de {author}"),
                    _ => format!("Thread by {author}"),
                };
                Some(match first_line() {
                    Some(line) => format!("{start} - {}", shortened(&line, LONGEST_EXTRACT)),
                    None => start,
                })
            }
            Self::Date => Some(format!("{author} · {}", day_of(facts.created_at))),
            Self::Custom(rules) => {
                let named = Named { facts, number };
                rules.iter().find_map(|rule| rule.name_of(&named))
            }
        };
        let name = name.as_deref().unwrap_or(author);
        shortened(&collapsed(name), LONGEST_NAME)
    }
}

impl Rule {
    fn of(saved: &Value) -> Self {
        let value = saved["value"].as_str().unwrap_or_default();
        match saved["type"].as_str().unwrap_or_default() {
            "first_line" => Self::FirstLine,
            "embed_title" => Self::EmbedTitle,
            PATTERN => Self::Found(pattern(value)),
            _ => Self::Template(value.to_string()),
        }
    }

    /// `None` for the next rule to be tried.
    fn name_of(&self, named: &Named<'_>) -> Option<String> {
        let facts = named.facts;
        match self {
            Self::Template(template) => named.filled(template),
            Self::FirstLine => first_line(&facts.content),
            Self::EmbedTitle => said(&facts.embed_title),
            Self::Found(pattern) => {
                let found = pattern
                    .as_ref()?
                    .first_group(&facts.content, LONGEST_TEXT)?;
                said(found)
            }
        }
    }
}

impl Named<'_> {
    /// `template` with what its places name. One nobody knows stays as it is; one with
    /// nothing to say gives up the whole: « Bug : » alone would name nothing.
    fn filled(&self, template: &str) -> Option<String> {
        let mut is_missing = false;
        let filled = PLACE.replace_all(template, |place: &Captures<'_>| {
            let value = self.value_of(&place[1]);
            is_missing |= value.as_ref().is_some_and(String::is_empty);
            value.unwrap_or_else(|| place[0].to_string())
        });
        let filled = filled.into_owned();
        if is_missing { None } else { said(&filled) }
    }

    fn value_of(&self, name: &str) -> Option<String> {
        let facts = self.facts;
        Some(match name {
            "displayName" => facts.author_name.clone(),
            "username" => facts.author_username.clone(),
            "firstLine" => first_line(&facts.content).unwrap_or_default(),
            "content" => collapsed(&facts.content),
            "embedTitle" => collapsed(&facts.embed_title),
            "channel" => facts.channel_name.clone(),
            "date" => day_of(facts.created_at),
            "time" => written(facts.created_at, "%H:%M"),
            "count" => self.number.to_string(),
            _ => return None,
        })
    }
}

/// `text` on one line; `None` when it says nothing.
fn said(text: &str) -> Option<String> {
    Some(collapsed(text)).filter(|text| !text.is_empty())
}

/// The first line that says something, without what Discord draws it with.
fn first_line(content: &str) -> Option<String> {
    content.split('\n').find_map(|line| {
        let line = HEAD.replace(line, "");
        said(&line.replace(['*', '_', '~', '`', '|'], ""))
    })
}

fn shortened(text: &str, longest: usize) -> String {
    if length(text) <= longest {
        return text.to_string();
    }
    let kept = cut_text(text, longest - 1);
    format!("{}…", kept.trim_end_matches(is_script_space))
}

/// Both languages of the bot write it so: `31/12/2026`.
fn day_of(moment: NaiveDateTime) -> String {
    written(moment, "%d/%m/%Y")
}

/// On the clock of Paris, as most of those who use the bot.
fn written(moment: NaiveDateTime, form: &str) -> String {
    Paris.from_utc_datetime(&moment).format(form).to_string()
}
