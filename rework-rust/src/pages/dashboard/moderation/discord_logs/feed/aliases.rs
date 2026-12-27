//! The names a file of the logs hides.
use runique::prelude::*;

use super::entries::LogEntry;
use tools::writing::translated_texts::text;

/// `Membre 1`, `Membre 2`… in the place of the names, the same for the same person. Without any,
/// the names stay.
#[derive(Default)]
pub struct Aliases {
    by_person: HashMap<String, String>,
    /// The names to look for in the texts.
    names: Vec<(String, String)>,
}

impl Aliases {
    pub fn among(entries: &[LogEntry]) -> Self {
        let mut aliases = Self::default();
        let member = text("lgj_member_alias");
        for entry in entries {
            let next = format!("{member} {}", aliases.by_person.len() + 1);
            let alias = aliases.by_person.entry(entry.person().to_string());
            let alias = alias.or_insert(next).clone();
            let name = &entry.actor.name;
            let is_known = aliases.names.iter().any(|(known, _)| known == name);
            if name.chars().count() > 1 && !is_known {
                aliases.names.push((name.clone(), alias));
            }
        }
        // The longest first: a name may be in another.
        aliases
            .names
            .sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
        aliases
    }

    pub fn of(&self, entry: &LogEntry) -> String {
        let alias = self.by_person.get(entry.person());
        alias.unwrap_or(&entry.actor.name).clone()
    }

    pub fn hide_in(&self, text: String) -> String {
        self.names
            .iter()
            .fold(text, |text, (name, alias)| replaced(&text, name, alias))
    }
}

/// `text` with `name` replaced, whatever its capitals.
fn replaced(text: &str, name: &str, alias: &str) -> String {
    let is_same = |a: char, b: char| a.to_lowercase().eq(b.to_lowercase());
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let mut letters = rest.chars();
        let is_there = name
            .chars()
            .all(|wanted| letters.next().is_some_and(|letter| is_same(letter, wanted)));
        if is_there {
            written.push_str(alias);
            rest = letters.as_str();
        } else {
            written.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    written
}
