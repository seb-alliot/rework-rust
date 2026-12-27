//! The texts of the Discord previews.
use runique::prelude::HashMap;

use tools::discord::discord_text::{Piece, pieces_naming};

/// Stands for the members of the examples, who have no id.
const FIRST_ID: usize = 900_000_000_000_000_000;

/// `text` with its `@name`s drawn as mentions: an example names people as they read,
/// where Discord writes their id.
pub fn example_pieces(text: &str) -> Vec<Piece> {
    let mut names = HashMap::new();
    let mut parts = text.split('@');
    let mut written = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let is_in_name = |one: char| one.is_ascii_alphanumeric() || "_.-".contains(one);
        let end = part
            .find(|one: char| !is_in_name(one))
            .unwrap_or(part.len());
        let (name, rest) = part.split_at(end);
        if written.ends_with('<') || matches!(name, "" | "everyone" | "here") {
            written.push('@');
            written.push_str(part);
            continue;
        }
        let id = (FIRST_ID + names.len()).to_string();
        for part in ["<@", &id, ">", rest] {
            written.push_str(part);
        }
        names.insert(id, format!("@{name}"));
    }
    pieces_naming(&written, &names)
}
