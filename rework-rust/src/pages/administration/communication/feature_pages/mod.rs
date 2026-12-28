//! `/admin/feature-pages`: the pages of Kotbo's website, one for each feature,
//! as `admin/FeaturePages.svelte`. `?open=` shows one beside the list, or a new
//! one, written in French and in English.
mod bot_answers;
mod page_content;
mod page_texts;
mod writes;

use runique::prelude::*;

use administration_communication::feature_pages as pages;
use administration_frame::{console::Console, visit::Visit};
use bot_answers::Answer;
use page_content::FeaturePages;
use tools::{
    answers::route_answers::read_long_answer_or_say, page::page_links::query_of,
    writing::translated_texts::text,
};

pub use writes::{add, edit, import, remove};

const TEMPLATE: &str = "pages/administration/feature_pages.html";

const PATH: &str = "/admin/feature-pages";

/// `?open=` of a page not written yet.
const NEW: &str = "new";

const PUBLISHED: &str = "published";

const DRAFT: &str = "draft";

/// The most characters a search engine shows of a name, a title and a
/// description.
const NAME_SHOWN: usize = 40;

const TITLE_SHOWN: usize = 60;

const DESCRIPTION_SHOWN: usize = 160;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    open: String,
}

pub async fn feature_pages(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let read = pages::read_listed(visit.engine(), visit.admin(), &asked.open);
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
