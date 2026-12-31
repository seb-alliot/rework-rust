//! The texts of the bot, `locales/{fr,en}/bot.json`, in the language of the server and not
//! in the member's.
use runique::translation::Lang;

use super::format::filled;

pub fn said(lang: Lang, name: &str) -> String {
    lang.get(&format!("bot.{name}")).into_owned()
}

/// [`said`], its `{count}` replaced.
pub fn said_counted(lang: Lang, name: &str, count: usize) -> String {
    said_with(lang, name, &[("count", &count.to_string())])
}

/// [`said`], each `{key}` replaced by its value.
pub fn said_with(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(said(lang, name), |said, (key, value)| {
        filled(said, key, value)
    })
}
