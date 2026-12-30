//! The banned words, which watch over the messages while AegisAI is out of reach.
// Bot: bannedWordsService.ts, `loadBannedWords`, `containsBannedWord`.
use runique::{prelude::*, sea_orm::Condition};

use crate::message_filters::short_memory::ShortMemory;
use base_writing::sent_values::length;
use entities_protection::banned_word::{Column, Entity};
use guild_core::network::data_server;

const FRESH_FOR: Duration = Duration::from_secs(60);
/// Shorter, a word only counts alone between two spaces or two signs.
const LEAST_AMONG_SIGNS: usize = 4;
/// From this length, a word counts even inside another.
const LEAST_INSIDE: usize = 6;

static WORDS: LazyLock<ShortMemory<Vec<String>>> = LazyLock::new(|| ShortMemory::new(FRESH_FOR));
static BETWEEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\s\p{P}\p{S}]+").expect("the pattern is valid"));

/// Whether `text` has one of the words of the server, or of those of every server.
pub async fn are_in(db: &ADb, guild_id: &str, text: &str) -> Result<bool, DbErr> {
    let words = match WORDS.recall(guild_id) {
        Some(words) => words,
        None => WORDS.keep(guild_id, read(db, guild_id).await?),
    };
    let text = text.to_lowercase();
    let alone: HashSet<&str> = BETWEEN.split(&text).collect();
    Ok(words
        .iter()
        .any(|word| alone.contains(word.as_str()) || is_in(&text, word)))
}

async fn read(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let of_all_or_its_own = Condition::any()
        .add(Column::GuildId.is_null())
        .add(Column::GuildId.eq(data_id));
    let words: Vec<String> = search!(Entity => Enabled eq true)
        .filter(of_all_or_its_own)
        .into_select()
        .select_only()
        .column(Column::Word)
        .into_tuple()
        .all(db)
        .await?;
    let words = words.iter().map(|word| word.trim().to_lowercase());
    Ok(words.filter(|word| !word.is_empty()).collect())
}

fn is_in(text: &str, word: &str) -> bool {
    let size = length(word);
    if size >= LEAST_INSIDE {
        return text.contains(word);
    }
    size >= LEAST_AMONG_SIGNS
        && text.match_indices(word).any(|(at, _)| {
            let (before, from) = text.split_at(at);
            let (_, after) = from.split_at(word.len());
            !before.chars().next_back().is_some_and(is_letter)
                && !after.chars().next().is_some_and(is_letter)
        })
}

/// Latin with its accents, and Cyrillic.
fn is_letter(character: char) -> bool {
    matches!(
        character,
        'a'..='z' | 'A'..='Z' | 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ' | '\u{400}'..='\u{4FF}'
    )
}
