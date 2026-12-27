//! What the page shows of what is asked.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use super::{
    API, DESCRIPTION_SHOWN, DRAFT, NAME_SHOWN, NEW, PUBLISHED, TITLE_SHOWN, address,
    bot_answers::{Answer, FeaturePage, InBoth, Written},
    page_texts::TEXTS,
};
use administration_frame::{figures::day, searched_list::ListTools};
use tools::writing::{
    kept_texts::kept_texts,
    local_dates::LocalDate,
    translated_texts::{Texts, counted, text, text_with},
};

/// What a page may lack in a language, as the route that saves it says it.
const LACKS: [(&str, &str); 8] = [
    ("name", "api.feature_page_lacks_name"),
    ("title", "api.feature_page_lacks_title"),
    ("description", "api.feature_page_lacks_description"),
    ("h1", "api.feature_page_lacks_h1"),
    ("lead", "api.feature_page_lacks_lead"),
    ("section", "api.feature_page_lacks_section"),
    ("sections", "api.feature_page_unfinished_section"),
    ("faq", "api.feature_page_unfinished_question"),
];

/// What `pages/administration/feature_pages.html` shows.
#[derive(Serialize)]
pub(super) struct FeaturePages {
    failure: Option<String>,
    can_rebuild: bool,
    without_draft: Option<String>,
    tools: ListTools,
    rows: Vec<Row>,
    editor: Option<Editor>,
    imported: String,
    all_there: String,
    opens_new: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Row {
    name: String,
    addresses: String,
    words: String,
    state: &'static str,
    is_published: bool,
    missing: Option<String>,
    date: LocalDate,
    opens: String,
}

/// A page opened beside the list.
#[derive(Serialize)]
struct Editor {
    /// Empty for a new one.
    id: String,
    title: String,
    writes: String,
    key: String,
    slug: InBoth<String>,
    modules: String,
    position: i32,
    is_published: bool,
    languages: [Language; 2],
    /// What the script says is missing, by language then by name.
    lacks: Value,
    /// What saving a published page says.
    saved: String,
    remove_question: String,
}

#[derive(Serialize)]
struct Language {
    id: &'static str,
    label: String,
    written: Written,
    name_shown: usize,
    title_shown: usize,
    description_shown: usize,
}

impl FeaturePages {
    pub(super) fn of(answer: Answer, open: &str, failure: Option<String>) -> Self {
        let pages = &answer.pages;
        let published = pages.iter().filter(|page| page.published).count();
        let without_draft = answer.modules_without_seed.join(", ");
        let editor = if failure.is_some() {
            None
        } else if open == NEW {
            let last = pages.iter().map(|page| page.position).max();
            Some(FeaturePage::blank(last.unwrap_or_default().max(0) + 1))
        } else {
            pages.iter().find(|page| page.id == open).cloned()
        };
        Self {
            can_rebuild: answer.rebuild_configured || failure.is_some(),
            without_draft: (!without_draft.is_empty())
                .then(|| text_with("cns_ftp_without_draft", &[("modules", &without_draft)])),
            tools: ListTools::of(
                "cns_ftp_search",
                ("cns_ftp_count_one", "cns_ftp_count_many"),
                &[
                    ("", "cns_prf_all", pages.len()),
                    (PUBLISHED, "cns_ftp_published_many", published),
                    (DRAFT, "cns_ftp_draft_many", pages.len() - published),
                ],
            ),
            rows: pages.iter().map(Row::of).collect(),
            editor: editor.map(|page| Editor::of(page, answer.rebuild_configured)),
            imported: text_with(
                "afp_imported",
                &[("created", "{created}"), ("published", "{published}")],
            ),
            all_there: text("afp_all_have_page"),
            opens_new: address(NEW),
            failure,
            text: kept_texts(TEXTS),
        }
    }
}

impl Row {
    pub(super) fn of(page: &FeaturePage) -> Self {
        let InBoth { fr, en } = &page.slug;
        let missing = page.missing.len() as i64;
        Self {
            name: page.said().to_string(),
            addresses: format!("/fonctionnalites/{fr} · /en/features/{en}"),
            words: [
                page.key.as_str(),
                fr,
                en,
                &page.content.fr.name,
                &page.content.en.name,
            ]
            .join(" "),
            state: if page.published { PUBLISHED } else { DRAFT },
            is_published: page.published,
            missing: (!page.published && missing > 0)
                .then(|| counted(missing, "cns_ftp_missing_one", "cns_ftp_missing_many")),
            date: day(page.updated_at.as_ref()),
            opens: address(&page.id),
        }
    }
}

impl Editor {
    pub(super) fn of(page: FeaturePage, can_rebuild: bool) -> Self {
        let name = page.said().to_string();
        let mut remove_question = text_with("cns_ftp_remove_question", &[("name", &name)]);
        if page.published {
            remove_question += &format!("\n{}", text("cns_ftp_remove_online"));
        }
        let is_new = page.id.is_empty();
        let InBoth { fr, en } = page.content;
        Self {
            title: if is_new { text("cns_ftp_new") } else { name },
            writes: if is_new {
                format!("POST {API}")
            } else {
                format!("PUT {API}/{}", page.id)
            },
            key: page.key,
            slug: page.slug,
            modules: page.modules.join(", "),
            position: page.position,
            is_published: page.published,
            languages: [
                Language::of("fr", "cns_ftp_french", fr),
                Language::of("en", "cns_ftp_english", en),
            ],
            lacks: json!({
                "fr": lacks("api.feature_page_french"),
                "en": lacks("api.feature_page_english"),
            }),
            saved: text(if can_rebuild {
                "afp_saved_rebuilding"
            } else {
                "afp_saved_next_deploy"
            }),
            remove_question,
            id: page.id,
        }
    }
}

/// What to say of each thing missing in `language`.
fn lacks(language: &str) -> HashMap<&'static str, String> {
    let language = t(language);
    LACKS
        .into_iter()
        .map(|(name, said)| (name, tf(said, &[&language])))
        .collect()
}

impl Language {
    pub(super) fn of(id: &'static str, label: &str, written: Written) -> Self {
        Self {
            id,
            label: text(label),
            written,
            name_shown: NAME_SHOWN,
            title_shown: TITLE_SHOWN,
            description_shown: DESCRIPTION_SHOWN,
        }
    }
}
