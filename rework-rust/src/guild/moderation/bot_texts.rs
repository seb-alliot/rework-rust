//! The texts of the bot's catalogue, with what they are about.
use runique::translation::Lang;

/// The text `key` of the bot, each `{name}` of `values` replaced. In one pass: a reason
/// holding `{url}` stays as it was written.
pub fn said(lang: Lang, key: &str, values: &[(&str, &str)]) -> String {
    filled(&lang.get(&format!("bot.{key}")), values)
}

/// `text` with each `{name}` of `values` replaced, the others kept.
pub fn filled(text: &str, values: &[(&str, &str)]) -> String {
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        written.push_str(&rest[..start]);
        rest = &rest[start..];
        let named = rest.find('}').and_then(|end| {
            let name = &rest[1..end];
            let (_, value) = values.iter().find(|(known, _)| *known == name)?;
            Some((end, value))
        });
        match named {
            Some((end, value)) => {
                written.push_str(value);
                rest = &rest[end + 1..];
            }
            None => {
                written.push('{');
                rest = &rest[1..];
            }
        }
    }
    written.push_str(rest);
    written
}
