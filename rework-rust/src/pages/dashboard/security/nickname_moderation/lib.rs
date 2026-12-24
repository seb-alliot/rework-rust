//! `/dashboard/{guild_id}/security/filters/nicknames`: the nicknames the bot
//! replaces, the banned words, and who escapes them.
mod page_content;
mod routes;
mod texts;
mod word_lists;
mod writes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use base::common::web::response::Failure;
use formulaires::nicknames::{AllowedNickname, BannedWord, BannedWordSwitch, ExemptMember};
use guild_automod::{banned_words, nickname_moderation};
use guild_core::{access::Own, language};
use page_content::{Config, Content, exempt};
use pages_core::dashboard::{
    layout::page_frame,
    security::{
        answers::blank,
        filter_tabs::{FILTERS, filter_page, filter_tabs},
    },
    shared::{
        answers::route_answers::read_answer,
        figures::measures::PageTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        people::shown_members::MemberFiles,
        writing::translated_texts::{Texts, texts},
    },
};
use word_lists::{Language, Words};

pub use routes::routes;
pub use writes::{add_word, change_settings, change_word};

const TEMPLATE: &str = "pages/dashboard/security/nickname_moderation.html";

/// The parts of the page its buttons change.
const PARTS: &str = "pages/dashboard/security/_nickname_parts.html";

const TAB: &str = "nicknames";

const MODULE: &str = "nickname_moderation";

#[derive(Deserialize)]
pub struct InPath {
    list: Option<String>,
}

/// What `pages/dashboard/security/nickname_moderation.html` shows.
#[derive(Serialize)]
struct NicknamesPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    may_manage: bool,
    /// Where the page writes, after what follows it.
    here: String,
    /// What is said after the address of a setting: the words shown.
    from: &'static str,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

pub async fn nickname_moderation(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let list = in_path.ok().and_then(|Path(InPath { list })| list);
    let is_own = match list.as_deref() {
        None => true,
        Some("global") => false,
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    show(&engine, &visit, request, is_own, Sent::default()).await
}

/// A form refused, with its errors.
#[derive(Default)]
struct Sent {
    word: Option<BannedWord>,
}

impl Sent {
    fn word(form: BannedWord) -> Self {
        Self { word: Some(form) }
    }
}

/// The page, or its parts for htmx. `is_own`: it shows the words of the server.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    is_own: bool,
    sent: Sent,
) -> Result<Response, Failure> {
    let (shell, config, words, language) = tokio::join!(
        page_frame::load(engine, &visit.member, FILTERS),
        read_answer::<Config>(nickname_moderation::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Words>(banned_words::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        read_answer::<Language>(language::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let content = match config.zip(words).filter(|_| !is_off) {
        Some((config, words)) => {
            let files = MemberFiles::of(visit, &state);
            Some(Content {
                exempt: exempt(visit, &config.bypass, &files).await,
                ..Content::of(config, words, language, id, is_own)
            })
        }
        None => None,
    };
    let page = NicknamesPage {
        is_off,
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        here: filter_page(id, TAB),
        from: if is_own { "" } else { "?from=global" },
        content,
        text: texts(texts::TEXTS),
    };
    let word = sent
        .word
        .unwrap_or_else(|| blank(&request, BannedWord::NAME));
    let switch: BannedWordSwitch = blank(&request, BannedWordSwitch::NAME);
    let nickname: AllowedNickname = blank(&request, AllowedNickname::NAME);
    let member: ExemptMember = blank(&request, ExemptMember::NAME);
    request.context.insert("new_word", &word);
    request.context.insert("word_switch", &switch);
    request.context.insert("new_nickname", &nickname);
    request.context.insert("new_member", &member);
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "nicknames", &page))
}
