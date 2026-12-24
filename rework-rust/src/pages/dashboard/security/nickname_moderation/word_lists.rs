//! The banned words, by language and by category.
use runique::prelude::*;

use super::{TAB, page_content::Config};
use pages_core::dashboard::{
    security::filter_tabs::filter_page,
    shared::{
        figures::measures::CountedTab,
        writing::translated_texts::{number, text, text_with},
    },
};

/// The kinds of words the bot knows, with their label and their color.
const CATEGORIES: [(&str, &str, &str); 7] = [
    ("custom", "nm_cat_custom", "primary"),
    ("racism", "nm_cat_racism", "danger"),
    ("threat", "nm_cat_threat", "threat"),
    ("sexual", "nm_cat_sexual", "sexual"),
    ("lgbtphobia", "nm_cat_lgbtphobia", "lgbtphobia"),
    ("hate", "nm_cat_hate", "danger"),
    ("insult", "nm_cat_insult", "warning"),
];

/// `/banned-words`
#[derive(Deserialize)]
pub(super) struct Words {
    global: Vec<Word>,
    custom: Vec<Word>,
}

#[derive(Deserialize)]
pub(super) struct Word {
    id: String,
    pub(super) word: String,
    category: String,
    pub(super) enabled: bool,
}

/// `/language`, the one of the bot on the server.
#[derive(Deserialize)]
pub(super) struct Language {
    pub(super) locale: String,
}

#[derive(Serialize)]
pub(super) struct WordList {
    tabs: Vec<CountedTab>,
    /// The words of the server, else those of every server.
    is_own: bool,
    /// The switch to turn on for these words to count, when it is off.
    off_switch: Option<&'static str>,
    off_text: String,
    words: Vec<ShownWord>,
    count: String,
}

#[derive(Serialize)]
struct ShownWord {
    id: String,
    word: String,
    category: String,
    tone: &'static str,
    is_on: bool,
    remove: String,
    removed: String,
}

#[derive(Serialize)]
pub(super) struct Allowed {
    name: String,
    remove: String,
    removed: String,
}

impl WordList {
    pub(super) fn of(words: Words, config: &Config, guild_id: &str, is_own: bool) -> Self {
        let tab = |tab: &str, label: &str, icon, words: &[Word], active| CountedTab {
            label: text(label),
            icon,
            href: filter_page(guild_id, &format!("{TAB}{tab}")),
            active,
            count: Some(number(words.len() as i64)),
        };
        let tabs = vec![
            tab("", "nm_tab_custom_label", "user", &words.custom, is_own),
            tab(
                "/global",
                "nm_tab_global_label",
                "globe",
                &words.global,
                !is_own,
            ),
        ];
        let (shown, switch, is_on, off_text, count) = if is_own {
            (
                words.custom,
                "checkCustom",
                config.check_custom,
                "nm_custom_disabled",
                "nm_custom_count",
            )
        } else {
            (
                words.global,
                "checkGlobal",
                config.check_global,
                "nm_global_disabled",
                "nm_global_count",
            )
        };
        Self {
            tabs,
            is_own,
            off_switch: (!is_on).then_some(switch),
            off_text: text(off_text),
            count: text_with(count, &[("count", &number(shown.len() as i64))]),
            words: shown.into_iter().map(ShownWord::of).collect(),
        }
    }
}

impl ShownWord {
    pub(super) fn of(word: Word) -> Self {
        let (_, category, tone) = CATEGORIES
            .into_iter()
            .find(|(category, ..)| *category == word.category)
            .unwrap_or(CATEGORIES[0]);
        let with_word = |name| text_with(name, &[("word", &word.word)]);
        Self {
            category: text(category),
            tone,
            is_on: word.enabled,
            remove: with_word("nm_delete_word"),
            removed: with_word("nm_word_deleted"),
            id: word.id,
            word: word.word,
        }
    }
}

impl Allowed {
    pub(super) fn of(name: String) -> Self {
        let with_item = |text| text_with(text, &[("item", &name)]);
        Self {
            remove: with_item("nm_remove_item"),
            removed: with_item("nm_nick_removed"),
            name,
        }
    }
}
