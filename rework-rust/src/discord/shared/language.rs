//! The texts of the bot: `locales/{fr,en}/bot.json`, in the language of the server and
//! not in the member's.
use runique::translation::Lang;

use base_writing::format::filled;

/// The language `chosen` on the server, else the one it declares on Discord, else
/// English.
pub fn spoken(chosen: Option<&str>, declared: Option<&str>) -> Lang {
    match chosen {
        Some("fr") => Lang::Fr,
        Some("en") => Lang::En,
        _ => closest(declared),
    }
}

/// The language to speak to whom Discord says uses `locale`.
pub fn closest(locale: Option<&str>) -> Lang {
    let language = locale.and_then(|locale| locale.get(..2));
    if language.is_some_and(|language| language.eq_ignore_ascii_case("fr")) {
        Lang::Fr
    } else {
        Lang::En
    }
}

pub fn said(lang: Lang, name: &str) -> String {
    lang.get(&format!("bot.{name}")).into_owned()
}

/// [`said`], each `{key}` replaced by its value.
pub fn said_with(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(said(lang, name), |said, (key, value)| {
        filled(said, key, value)
    })
}
