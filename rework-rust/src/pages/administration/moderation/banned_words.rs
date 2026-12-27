//! `/admin/content`: the words refused on every server, as
//! `admin/Content.svelte`. Each is saved as it is changed.
use runique::prelude::*;

use administration_frame::{console::Console, visit::Visit};
use administration_moderation::banned_words as words;
use tools::{
    answers::route_answers::read_long_answer_or_say,
    figures::measures::CountedTab,
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, counted, number, text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/banned_words.html";
const PATH: &str = "/admin/content";
const PER_PAGE: usize = 25;
const CATEGORIES: [(&str, &str); 7] = [
    ("custom", "nm_cat_custom"),
    ("racism", "nm_cat_racism"),
    ("threat", "nm_cat_threat"),
    ("sexual", "nm_cat_sexual"),
    ("lgbtphobia", "nm_cat_lgbtphobia"),
    ("hate", "nm_cat_hate"),
    ("insult", "nm_cat_insult"),
];

const TEXTS: &[&str] = &[
    "acnt_global_word_updated",
    "audit_next",
    "audit_previous",
    "cns_refresh",
    "cns_search_clear",
    "cns_wrd_active",
    "cns_wrd_categories",
    "cns_wrd_category",
    "cns_wrd_clean",
    "cns_wrd_clean_question",
    "cns_wrd_clean_yes",
    "cns_wrd_import",
    "cns_wrd_import_about",
    "cns_wrd_import_analyse",
    "cns_wrd_import_file",
    "cns_wrd_import_format",
    "cns_wrd_import_loaded",
    "cns_wrd_import_none",
    "cns_wrd_import_reset",
    "cns_wrd_import_words",
    "cns_wrd_none",
    "cns_wrd_none_about",
    "cns_wrd_none_found",
    "cns_wrd_none_found_about",
    "cns_wrd_preview",
    "cns_wrd_preview_about",
    "cns_wrd_preview_remove",
    "cns_wrd_preview_save",
    "cns_wrd_search",
    "cns_wrd_word",
    "common_delete",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    search: String,
    category: String,
    page: usize,
}

#[derive(Deserialize)]
struct Answer {
    words: Vec<Word>,
}

#[derive(Deserialize)]
struct Word {
    id: String,
    word: String,
    category: String,
    enabled: bool,
}

/// What `pages/administration/banned_words.html` shows.
#[derive(Serialize)]
struct BannedWords {
    failure: Option<String>,
    search: String,
    filters: Vec<CountedTab>,
    count: String,
    has_words: bool,
    rows: Vec<Row>,
    /// `Page 1 sur 4`.
    page: String,
    previous: Option<String>,
    next: Option<String>,
    categories: Vec<Category>,
    /// Said by the bot once an import or a cleaning is over.
    imported: String,
    cleaned: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Category {
    value: &'static str,
    label: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    word: String,
    category: String,
    is_on: bool,
    turn_on: String,
    remove: String,
    remove_question: String,
}

pub async fn banned_words(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let read = words::read(visit.engine(), visit.admin());
    let (words, failure) = match read_long_answer_or_say::<Answer>(read).await {
        Ok(answer) => (answer.words, None),
        Err(why) => (Vec::new(), Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_wrd_desc"));
    let page = BannedWords::of(words, &asked, failure);
    visit.show(TEMPLATE, &console, "words", &page).await
}

fn address(search: &str, category: &str, page: usize) -> String {
    let page = if page > 1 {
        page.to_string()
    } else {
        String::new()
    };
    let query = query_of(&[("search", search), ("category", category), ("page", &page)]);
    format!("{PATH}{query}")
}

impl BannedWords {
    fn of(words: Vec<Word>, asked: &Asked, failure: Option<String>) -> Self {
        let search = asked.search.trim();
        let picked = CATEGORIES.into_iter().find(|(id, _)| *id == asked.category);
        let picked = picked.map_or("", |(id, _)| id);
        let has_words = !words.is_empty();
        let mut filters = vec![CountedTab {
            label: text("cns_prf_all"),
            href: address(search, "", 1),
            icon: "",
            count: Some(number(words.len() as i64)),
            active: picked.is_empty(),
        }];
        for (id, name) in CATEGORIES {
            let count = words.iter().filter(|word| word.category == id).count();
            if count > 0 {
                filters.push(CountedTab {
                    label: text(name),
                    href: address(search, id, 1),
                    icon: "",
                    count: Some(number(count as i64)),
                    active: id == picked,
                });
            }
        }

        let needle = search.to_lowercase();
        let kept: Vec<Word> = words
            .into_iter()
            .filter(|word| picked.is_empty() || word.category == picked)
            .filter(|word| needle.is_empty() || word.word.to_lowercase().contains(&needle))
            .collect();
        let pages = kept.len().div_ceil(PER_PAGE).max(1);
        let page = asked.page.clamp(1, pages);
        Self {
            failure,
            search: search.to_string(),
            filters,
            count: counted(kept.len() as i64, "cns_wrd_count_one", "cns_wrd_count_many"),
            has_words,
            page: text_with(
                "audit_page_of",
                &[
                    ("page", &number(page as i64)),
                    ("pages", &number(pages as i64)),
                ],
            ),
            previous: (page > 1).then(|| address(search, picked, page - 1)),
            next: (page < pages).then(|| address(search, picked, page + 1)),
            rows: kept
                .into_iter()
                .skip((page - 1) * PER_PAGE)
                .take(PER_PAGE)
                .map(Row::of)
                .collect(),
            categories: CATEGORIES
                .into_iter()
                .map(|(value, name)| Category {
                    value,
                    label: text(name),
                })
                .collect(),
            imported: text_with(
                "acnt_global_words_updated",
                &[("created", "{createdCount}"), ("updated", "{updatedCount}")],
            ),
            cleaned: text_with(
                "acnt_cleanup_done",
                &[("kept", "{cleanedCount}"), ("removed", "{duplicateCount}")],
            ),
            text: kept_texts(TEXTS),
        }
    }
}

impl Row {
    fn of(word: Word) -> Self {
        let named = [("word", word.word.as_str())];
        Self {
            turn_on: text_with("cns_wrd_turn_on", &named),
            remove: text_with("cns_wrd_remove", &named),
            remove_question: text_with("cns_wrd_remove_question", &named),
            is_on: word.enabled,
            id: word.id,
            word: word.word,
            category: word.category,
        }
    }
}
