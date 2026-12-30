//! What is looked for in a message, as Discord writes it. The spaces are those of
//! JavaScript: one more than here, U+FEFF, and one less, U+0085.
use runique::prelude::{LazyLock, Regex};

/// To write in a class, where it takes all but the spaces. What follows it there is taken
/// out too, up to the two brackets that close it.
pub(super) const NOT_SPACE_NOR: &str = r"[\S\x{85}&&[^\x{FEFF}";
pub(super) const SPACES: &str = r"[\s\x{FEFF}&&[^\x{85}]]*";

/// An emoji of a server: whether it moves, its name and its number.
pub(super) static SERVER_EMOJI: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"<(a?):([0-9A-Za-z_]{2,32}):([0-9]{17,20})>"));

/// An emoji with what changes it (its colour, those it is joined to), two letters of a flag,
/// or the key of a number.
pub(super) static WRITTEN_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"\p{Extended_Pictographic}",
        r"(?:\x{FE0F}|[\x{1F3FB}-\x{1F3FF}]|\x{200D}\p{Extended_Pictographic}\x{FE0F}?)*",
        r"|[\x{1F1E6}-\x{1F1FF}]{2}",
        r"|[#*0-9]\x{FE0F}?\x{20E3}",
    ))
});

pub(super) static ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r#"(?i-u:https?)://{NOT_SPACE_NOR}<>"'`|)\]]]+"#)));

/// A mention, a date or a command.
pub(super) static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"<(?:@[!&]?|#)[0-9]{17,20}>",
        r"|<t:[0-9]+(?::[a-zA-Z])?>",
        r"|</[0-9A-Za-z_ -]+:[0-9]{17,20}>",
    ))
});

/// Someone, or many, called by the message.
pub(super) static CALL: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"<@[!&]?[0-9]{17,20}>|@everyone|@here"));

pub(super) fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("a valid pattern")
}

/// A character JavaScript takes for a space.
pub(super) fn is_space(character: char) -> bool {
    character == '\u{FEFF}' || (character.is_whitespace() && character != '\u{85}')
}
