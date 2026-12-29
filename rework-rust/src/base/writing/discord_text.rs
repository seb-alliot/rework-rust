//! Texts the bot writes on Discord.

/// `text` shown as it is written: its signs format nothing. An address or an
/// emoji of a server keeps its underscores, which Discord doesn't format there.
// Bot: discord.js, `escapeMarkdown`.
pub fn without_format(text: &str) -> String {
    let mut written = String::with_capacity(text.len() + 8);
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        if let Some(end) = kept_whole(rest) {
            written.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
        let is_doubled = || {
            let mut near = rest.chars();
            near.next() == near.next()
        };
        match letter {
            '\\' | '`' | '*' | '_' => {
                written.push('\\');
                written.push(letter);
                rest = &rest[1..];
            }
            // A single one formats nothing.
            '~' | '|' if is_doubled() => {
                written.extend(['\\', letter, '\\', letter]);
                rest = &rest[2..];
            }
            _ => {
                written.push(letter);
                rest = &rest[letter.len_utf8()..];
            }
        }
    }
    written
}

/// The end of the address or the emoji `text` starts with.
fn kept_whole(text: &str) -> Option<usize> {
    if text.starts_with("https://") || text.starts_with("http://") {
        return Some(text.find(char::is_whitespace).unwrap_or(text.len()));
    }
    let name = text
        .strip_prefix("<a:")
        .or_else(|| text.strip_prefix("<:"))?;
    let (name, id) = name.split_once(':')?;
    let (id, _) = id.split_once('>')?;
    let is_emoji = !name.is_empty()
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !id.is_empty()
        && id.bytes().all(|c| c.is_ascii_digit());
    is_emoji.then(|| text.find('>').map_or(text.len(), |at| at + 1))
}
