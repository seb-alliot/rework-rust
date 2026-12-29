//! What the message of a tournament says of its format, and its long lists.
use runique::translation::Lang;

use crate::board::phases::{MOST_ENTRANTS, Phase, Rules};
use crate::board::swiss_rounds;
use base_writing::sent_values::{cut_text, length};

/// What a list takes of the message.
const LONGEST_FIELD: usize = 1024;

/// The bot's text `key`, each `{name}` replaced.
pub fn say(lang: &Lang, key: &str, params: &[(&str, &str)]) -> String {
    let text = lang.get(&format!("bot.tourney_{key}")).into_owned();
    params.iter().fold(text, |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

fn phase_name(phases: &[Phase], index: usize, lang: &Lang) -> String {
    match phases.get(index) {
        Some(phase) if !phase.name.is_empty() => phase.name.clone(),
        _ => {
            let number = (index + 1).to_string();
            say(lang, "phase_default_name", &[("number", &number)])
        }
    }
}

/// Where the players of a phase come from; empty for everyone who signed up.
fn source(phases: &[Phase], phase: &Phase, lang: &Lang) -> String {
    let source = phase.source;
    let (first, last) = (source.first.to_string(), source.last.to_string());
    let places = [("first", first.as_str()), ("last", last.as_str())];
    let said = match source.phase {
        Some(from) => {
            let from = phase_name(phases, from, lang);
            let places = [places[0], places[1], ("phase", from.as_str())];
            say(lang, "phase_from", &places)
        }
        None if source.first == 1 && source.last >= MOST_ENTRANTS => return String::new(),
        None => say(lang, "phase_from_entrants", &places),
    };
    format!(" {said}")
}

/// One line for each phase.
pub fn format_of(phases: &[Phase], entrants: usize, lang: &Lang) -> String {
    let count_of =
        |key: &str, count: &dyn ToString| say(lang, key, &[("count", &count.to_string())]);
    let lines = phases.iter().enumerate().map(|(index, phase)| {
        let kind = match &phase.rules {
            Rules::Single { .. } => say(lang, "phase_single", &[]),
            Rules::Double { .. } => say(lang, "phase_double", &[]),
            Rules::Groups { group_count, legs } => {
                let groups = count_of("phase_groups", group_count);
                if *legs == 2 {
                    format!("{groups} {}", say(lang, "phase_legs", &[]))
                } else {
                    groups
                }
            }
            Rules::Swiss { rounds } => count_of("phase_swiss", &swiss_rounds(*rounds, entrants)),
            Rules::Points { games, .. } => count_of("phase_points", games),
            Rules::Heats { lobby_size, keep } => {
                let (size, keep) = (lobby_size.to_string(), keep.to_string());
                say(lang, "phase_heats", &[("size", &size), ("keep", &keep)])
            }
        };
        let name = phase_name(phases, index, lang);
        format!("**{name}** : {kind}{}", source(phases, phase, lang))
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The `most` first names and how many are left, within that length.
pub fn listed(names: &[String], most: usize, lang: &Lang) -> String {
    let mut text = names[..Ord::min(most, names.len())].join(", ");
    if names.len() > most {
        let left = (names.len() - most).to_string();
        text = format!("{text}, {}", say(lang, "embed_more", &[("count", &left)]));
    }
    if length(&text) > LONGEST_FIELD {
        text = format!("{}…", cut_text(&text, LONGEST_FIELD - 1));
    }
    text
}

/// How long a vote lasts, in the unit that reads best.
pub fn vote_length(minutes: i32, lang: &Lang) -> String {
    let (key, count) = if minutes >= 60 {
        ("vote_hours", minutes / 60)
    } else {
        ("vote_minutes", minutes)
    };
    say(lang, key, &[("count", &count.to_string())])
}
