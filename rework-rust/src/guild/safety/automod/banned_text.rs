//! Whether a text has a banned word: a message, a nickname, the name of a channel.
// Bot: bannedWordsService.ts, `loadBannedWords`, `containsBannedWord`.
use runique::{prelude::*, sea_orm::Condition};

use base_database::data_server::data_server_of;
use base_writing::sent_values::length;
use entities_protection::banned_word::{Column, Entity};

/// Shorter, a word only counts alone between two spaces or two signs.
const LEAST_AMONG_SIGNS: usize = 4;
/// From this length, a word counts even inside another.
const LEAST_INSIDE: usize = 6;

static BETWEEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\s\p{P}\p{S}]+").expect("the pattern is valid"));

/// The lists to look into.
#[derive(Clone, Copy)]
pub struct Lists {
    /// The words banned on every server.
    pub of_all: bool,
    /// Those the server added.
    pub its_own: bool,
}

impl Lists {
    pub const BOTH: Self = Self {
        of_all: true,
        its_own: true,
    };
}

/// The words of some lists that are on, in small letters.
pub struct BannedWords(Vec<String>);

impl BannedWords {
    pub async fn of(db: &ADb, guild_id: &str, lists: Lists) -> Result<Self, DbErr> {
        if !lists.of_all && !lists.its_own {
            return Ok(Self(Vec::new()));
        }
        let mut wanted = Condition::any();
        if lists.of_all {
            wanted = wanted.add(Column::GuildId.is_null());
        }
        if lists.its_own {
            let data_id = data_server_of(db, guild_id, Entity).await;
            wanted = wanted.add(Column::GuildId.eq(data_id));
        }
        let words: Vec<String> = search!(Entity => Enabled eq true)
            .filter(wanted)
            .into_select()
            .select_only()
            .column(Column::Word)
            .into_tuple()
            .all(db)
            .await?;
        let words = words.iter().map(|word| word.trim().to_lowercase());
        Ok(Self(words.filter(|word| !word.is_empty()).collect()))
    }

    pub fn are_in(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        let alone: HashSet<&str> = BETWEEN.split(&text).collect();
        self.0
            .iter()
            .any(|word| alone.contains(word.as_str()) || is_in(&text, word))
    }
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
