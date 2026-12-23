//! `/admin/feature-pages`: the pages of Kotbo's website, one for each feature,
//! as `admin/FeaturePages.svelte`. `?open=` shows one beside the list, or a new
//! one, written in French and in English.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use super::{console::Console, figures::day, searched_list::ListTools, visit::Visit};
use crate::{
    administration::feature_pages as pages,
    pages::dashboard::shared::{
        local_dates::LocalDate,
        page_links::query_of,
        route_answers::read_long_answer_or_say,
        translated_texts::{Texts, counted, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/administration/feature_pages.html";
const PATH: &str = "/admin/feature-pages";
const API: &str = "/api/admin/feature-pages";
/// `?open=` of a page not written yet.
const NEW: &str = "new";
const PUBLISHED: &str = "published";
const DRAFT: &str = "draft";
/// The most characters a search engine shows of a name, a title and a
/// description.
const NAME_SHOWN: usize = 40;
const TITLE_SHOWN: usize = 60;
const DESCRIPTION_SHOWN: usize = 160;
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

const TEXTS: &[&str] = &[
    "afp_draft_saved",
    "afp_page_deleted",
    "cns_col_state",
    "cns_ftp_answer",
    "cns_ftp_back_to_draft",
    "cns_ftp_description",
    "cns_ftp_down",
    "cns_ftp_draft",
    "cns_ftp_faq",
    "cns_ftp_faq_about",
    "cns_ftp_faq_add",
    "cns_ftp_h1",
    "cns_ftp_head",
    "cns_ftp_import",
    "cns_ftp_import_about",
    "cns_ftp_key",
    "cns_ftp_lacks",
    "cns_ftp_lacks_first",
    "cns_ftp_lead",
    "cns_ftp_modules",
    "cns_ftp_name",
    "cns_ftp_new",
    "cns_ftp_no_rebuild",
    "cns_ftp_none",
    "cns_ftp_none_about",
    "cns_ftp_none_found",
    "cns_ftp_none_found_about",
    "cns_ftp_online",
    "cns_ftp_page",
    "cns_ftp_place",
    "cns_ftp_position",
    "cns_ftp_publish",
    "cns_ftp_published",
    "cns_ftp_question",
    "cns_ftp_question_remove",
    "cns_ftp_save_draft",
    "cns_ftp_section_add",
    "cns_ftp_section_points",
    "cns_ftp_section_remove",
    "cns_ftp_section_text",
    "cns_ftp_section_title",
    "cns_ftp_sections",
    "cns_ftp_see_en",
    "cns_ftp_see_fr",
    "cns_ftp_seo",
    "cns_ftp_slug_en",
    "cns_ftp_slug_fr",
    "cns_ftp_title",
    "cns_ftp_up",
    "cns_ftp_updated",
    "cns_language",
    "common_close",
    "common_delete",
    "common_save",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    open: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Answer {
    pages: Vec<FeaturePage>,
    /// A page published rebuilds the website.
    rebuild_configured: bool,
    modules_without_seed: Vec<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct FeaturePage {
    id: String,
    key: String,
    slug: InBoth<String>,
    modules: Vec<String>,
    content: InBoth<Written>,
    published: bool,
    position: i32,
    updated_at: Option<DateTime<Utc>>,
    missing: Vec<String>,
}

/// What is said in French and in English.
#[derive(Clone, Default, Deserialize, Serialize)]
struct InBoth<T> {
    fr: T,
    en: T,
}

/// A page in a language.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Written {
    name: String,
    title: String,
    description: String,
    h1: String,
    lead: String,
    sections: Vec<Section>,
    faq: Vec<Question>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Section {
    h2: String,
    body: String,
    points: Vec<String>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Question {
    q: String,
    a: String,
}

/// What `pages/administration/feature_pages.html` shows.
#[derive(Serialize)]
struct FeaturePages {
    failure: Option<String>,
    can_rebuild: bool,
    without_draft: Option<String>,
    tools: ListTools,
    rows: Vec<Row>,
    editor: Option<Editor>,
    imported: String,
    all_there: String,
    opens_new: String,
    text: Texts,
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

pub async fn feature_pages(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let read = pages::read(visit.engine(), visit.admin());
    let (answer, failure) = match read_long_answer_or_say::<Answer>(read).await {
        Ok(answer) => (answer, None),
        Err(why) => (Answer::default(), Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_ftp_desc"));
    let page = FeaturePages::of(answer, &asked.open, failure);
    visit.show(TEMPLATE, &console, "features", &page).await
}

fn address(open: &str) -> String {
    format!("{PATH}{}", query_of(&[("open", open)]))
}

impl FeaturePages {
    fn of(answer: Answer, open: &str, failure: Option<String>) -> Self {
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
            text: texts(TEXTS),
        }
    }
}

impl FeaturePage {
    /// A new one, with a first section to write.
    fn blank(position: i32) -> Self {
        let written = Written {
            sections: vec![Section::default()],
            ..Default::default()
        };
        Self {
            content: InBoth {
                fr: written.clone(),
                en: written,
            },
            position,
            ..Default::default()
        }
    }

    fn said(&self) -> &str {
        match self.content.fr.name.as_str() {
            "" => &self.key,
            name => name,
        }
    }
}

impl Row {
    fn of(page: &FeaturePage) -> Self {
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
    fn of(page: FeaturePage, can_rebuild: bool) -> Self {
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
    fn of(id: &'static str, label: &str, written: Written) -> Self {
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
