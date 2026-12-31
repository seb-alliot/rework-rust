//! The sanctions as a case shows them, by their name in the database.
use entities_sanctions::sanction::SanctionType;

/// Its name in the database, the one shown, and its emoji: in the order they are counted.
const KINDS: [(&str, &str, &str); 7] = [
    ("WARN", "Warn", "warning"),
    ("KICK", "Kick", "kick"),
    ("TIMEOUT", "Timeout", "mute"),
    ("TEMP_BAN", "Tempban", "ban"),
    ("BAN", "Ban", "ban"),
    ("SOFTBAN", "Softban", "ban"),
    ("JAIL", "Jail", "mute"),
];

fn found(kind: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    KINDS.iter().find(|(name, ..)| *name == kind)
}

pub fn label(kind: &str) -> &str {
    found(kind).map_or(kind, |(_, label, _)| *label)
}

pub fn emoji(kind: &str) -> &'static str {
    found(kind).map_or("moderation", |(.., emoji)| *emoji)
}

/// How many of each, those never given left out: `Warn ×2 · Ban ×1`. Empty when there is
/// none.
pub fn counted(count: impl Fn(&str) -> i64) -> String {
    let counts = KINDS.iter().map(|(name, label, _)| (label, count(name)));
    let shown = counts.filter(|(_, count)| *count > 0);
    let shown: Vec<String> = shown
        .map(|(label, count)| format!("{label} ×{count}"))
        .collect();
    shown.join(" · ")
}

pub fn count_of(counts: &[(SanctionType, i64)], kind: &str) -> i64 {
    let found = counts.iter().find(|(given, _)| given.db_value() == kind);
    found.map_or(0, |(_, count)| *count)
}
