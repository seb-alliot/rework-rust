//! The hateful symbols that Unicode has. Some have a religious or cultural meaning: a
//! server lets through those it chose.
// Bot: packages/shared/src/automod/hateSymbols.ts.
use runique::prelude::{LazyLock, Regex};

struct Symbol {
    /// As the settings of the server name it.
    id: &'static str,
    label: &'static str,
    pattern: Regex,
}

static SYMBOLS: LazyLock<[Symbol; 5]> = LazyLock::new(|| {
    [
        symbol("swastika", "croix gammée", "\u{5350}"),
        symbol("manji", "croix gammée inversée", "\u{534D}"),
        symbol(
            "svasti_tibetan",
            "svastika tibétain",
            r"[\x{0FD5}-\x{0FD8}]",
        ),
        symbol("ss_runes", "runes SS", r"\x{16CB}\s?\x{16CB}"),
        symbol("ss_lightning", "éclairs SS", r"\x{03DF}\s?\x{03DF}"),
    ]
});

fn symbol(id: &'static str, label: &'static str, pattern: &str) -> Symbol {
    Symbol {
        id,
        label,
        pattern: Regex::new(pattern).expect("the patterns of the symbols are valid"),
    }
}

/// What the first one found is called.
pub fn found_in(content: &str, allowed: &[String]) -> Option<&'static str> {
    let shown: String = content.chars().filter(|one| !is_invisible(*one)).collect();
    let mut refused = SYMBOLS
        .iter()
        .filter(|symbol| !allowed.iter().any(|id| id == symbol.id));
    let found = refused.find(|symbol| symbol.pattern.is_match(&shown))?;
    Some(found.label)
}

/// Slipped between two signs, it would hide them.
fn is_invisible(one: char) -> bool {
    matches!(
        one,
        '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{FE0E}' | '\u{FE0F}'
    )
}
