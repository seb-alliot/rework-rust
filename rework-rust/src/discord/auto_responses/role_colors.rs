//! The color of a role as the staff wrote it for discord.js: a name, `#ff8800`, its three
//! parts or its number.
use runique::prelude::serde_json::Value;

use base_security::crypto::random_bytes;
use base_writing::sent_values::is_truthy;

const NAMED: [(&str, u32); 30] = [
    ("Default", 0x000000),
    ("White", 0xffffff),
    ("Aqua", 0x1abc9c),
    ("Green", 0x57f287),
    ("Blue", 0x3498db),
    ("Yellow", 0xfee75c),
    ("Purple", 0x9b59b6),
    ("LuminousVividPink", 0xe91e63),
    ("Fuchsia", 0xeb459e),
    ("Gold", 0xf1c40f),
    ("Orange", 0xe67e22),
    ("Red", 0xed4245),
    ("Grey", 0x95a5a6),
    ("Navy", 0x34495e),
    ("DarkAqua", 0x11806a),
    ("DarkGreen", 0x1f8b4c),
    ("DarkBlue", 0x206694),
    ("DarkPurple", 0x71368a),
    ("DarkVividPink", 0xad1457),
    ("DarkGold", 0xc27c0e),
    ("DarkOrange", 0xa84300),
    ("DarkRed", 0x992d22),
    ("DarkGrey", 0x979c9f),
    ("DarkerGrey", 0x7f8c8d),
    ("LightGrey", 0xbcc0c0),
    ("DarkNavy", 0x2c3e50),
    ("Blurple", 0x5865f2),
    ("Greyple", 0x99aab5),
    ("DarkButNotBlack", 0x2c2f33),
    ("NotQuiteBlack", 0x23272a),
];
const HIGHEST: u32 = 0xffffff;

/// A color nobody can read.
pub struct Unreadable;

/// `None` when none was chosen.
pub fn read(written: Option<&Value>) -> Result<Option<u32>, Unreadable> {
    let Some(written) = written.filter(|written| is_truthy(written)) else {
        return Ok(None);
    };
    let color = match written {
        Value::String(text) => match text.as_str() {
            "Random" => random_bytes::<3>()
                .map(|[red, green, blue]| u32::from_be_bytes([0, red, green, blue])),
            text => named(text).or_else(|| hexadecimal(text)),
        },
        Value::Array(parts) if parts.len() != 3 => None,
        Value::Array(parts) => parts.iter().try_fold(0, |color, part| {
            let part = part.as_u64().and_then(|part| u8::try_from(part).ok())?;
            Some((color << 8) | u32::from(part))
        }),
        number => number.as_u64().and_then(|color| u32::try_from(color).ok()),
    };
    let color = color.filter(|color| *color <= HIGHEST);
    color.map(Some).ok_or(Unreadable)
}

fn named(text: &str) -> Option<u32> {
    let known = NAMED.iter().find(|(name, _)| *name == text)?;
    Some(known.1)
}

fn hexadecimal(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    let is_color = digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    if !is_color {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}
