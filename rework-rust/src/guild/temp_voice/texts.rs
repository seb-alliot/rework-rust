//! The texts of the bot, `locales/{fr,en}/bot.json`, in the language of the server.
use runique::translation::Lang;

use base_writing::format::filled;

pub fn said(lang: Lang, name: &str) -> String {
    lang.get(&format!("bot.{name}")).into_owned()
}

/// [`said`], each `{key}` replaced by its value.
pub fn said_with(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(said(lang, name), |said, (key, value)| {
        filled(said, key, value)
    })
}

/// `text` with a capital first.
pub fn capitalised(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}
