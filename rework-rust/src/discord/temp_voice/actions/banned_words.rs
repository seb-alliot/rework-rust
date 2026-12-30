//! The words a server bans, its own and those of Kotbo, looked for in a text
//! (`bannedWordsService.ts`).
use runique::{prelude::*, regex::Regex};

use base_database::data_server::data_server_of;
use entities_protection::banned_word::Entity;

/// A shorter word is only found alone: « con » isn't in « concert ».
const SHORTEST_INSIDE_SIGNS: usize = 4;
/// From there on it is found anywhere, even stuck to other letters.
const SHORTEST_ANYWHERE: usize = 6;

/// Whether `text` has one of them. When they can't be read, nothing is held back.
pub async fn are_in(db: &ADb, guild_id: &str, text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let data_id = data_server_of(db, guild_id, Entity).await;
    let of_kotbo = search!(Entity => GuildId isnull, Enabled eq true);
    let of_server = search!(Entity => GuildId eq data_id.as_str(), Enabled eq true);
    match tokio::try_join!(of_kotbo.all(db), of_server.all(db)) {
        Ok((of_kotbo, of_server)) => {
            let rows = of_kotbo.iter().chain(&of_server);
            let words = rows.map(|row| row.word.to_lowercase());
            holds_one(text, words)
        }
        Err(error) => {
            tracing::error!(%error, guild_id, "mots interdits illisibles");
            false
        }
    }
}

fn holds_one(text: &str, mut words: impl Iterator<Item = String>) -> bool {
    static SIGNS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[\s\p{P}\p{S}]+").expect("the pattern is right"));

    let text = text.to_lowercase();
    let alone: Vec<&str> = SIGNS.split(&text).collect();
    words.any(|word| {
        let word = word.trim();
        let length = word.encode_utf16().count();
        !word.is_empty()
            && (alone.contains(&word)
                || (length >= SHORTEST_INSIDE_SIGNS && is_between_signs(&text, word))
                || (length >= SHORTEST_ANYWHERE && text.contains(word)))
    })
}

/// Whether `word` is somewhere in `text` without a letter right before or after.
fn is_between_signs(text: &str, word: &str) -> bool {
    let mut from = 0;
    while let Some(found) = text[from..].find(word) {
        let start = from + found;
        let end = start + word.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        if !before.is_some_and(is_letter) && !after.is_some_and(is_letter) {
            return true;
        }
        // One letter further: the next one may overlap it.
        from = start + text[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Of the Latin and Cyrillic alphabets, the only ones it looks at.
fn is_letter(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z' | 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ' | '\u{400}'..='\u{4ff}')
}
