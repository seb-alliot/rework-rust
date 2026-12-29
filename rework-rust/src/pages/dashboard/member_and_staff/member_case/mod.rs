//! `/dashboard/{guild_id}/members/{user_id}/case/{tab}`: the detailed file of a
//! member, as `MemberCaseModal.svelte`. It has an address of its own in place of a
//! window over the page; the tab opened is the only one that asks for its data.
mod opened_case;
mod rail;
mod said;
mod tab_pages;
mod tabs;
mod texts;
mod trend;
mod writes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use self::tabs::{LayoutAnswer, Tab};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    layout::page_frame,
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use guild_core::access::Own;
use guild_members::member_file::{case as member_file, sheet_layout};
use opened_case::{Case, Content, is_in_window};
use page_member_sheet::case_file::{CaseFile, Profile};
use server_analytics_frame::drawing::member_curve;
use tools::{
    answers::route_answers::{read_answer, read_long_answer_or_why},
    forms::htmx_forms::{is_from_htmx, leaving_for},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

pub use self::writes::{
    OpenedCase, adjust_reputation, ask_verification, change_report, link_account, moderate,
    reset_reputation, unlink_account, write_note,
};
pub use crate::member_case::tab_pages::wellbeing::{add_note, open_case, open_notes};

const TEMPLATE: &str = "pages/dashboard/moderation/member_case.html";

/// The file alone, without its page.
const PART: &str = "pages/dashboard/moderation/_member_case_content.html";

const PATH: &str = "/members";

const WELLBEING: &str = "wellbeing";

#[derive(Deserialize)]
pub struct InPath {
    user_id: String,
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// Of the identity: the only changes shown.
    history: Option<String>,
    /// Of the messages.
    q: Option<String>,
    channel: Option<String>,
    from: Option<String>,
    to: Option<String>,
    /// Sent with the filters: an unchecked `deleted` isn't.
    filtered: Option<String>,
    deleted: Option<String>,
    offset: Option<String>,
    /// Of the sanctions: the one whose report is open, and whether it is written.
    sanction: Option<String>,
    edit: Option<String>,
    /// How the curve is drawn; its period is that of the contents too.
    #[serde(flatten)]
    curve: member_curve::Asked,
}

/// What `pages/dashboard/moderation/member_case.html` shows.
#[derive(Serialize)]
struct CasePage {
    id: String,
    name: String,
    /// Their sheet, which the file opens from.
    sheet: String,
    here: String,
    /// `None` when they aren't known, or can't be read.
    content: Option<Content>,
    is_unknown: bool,
    /// Its tabs then open in the window, and its reports out of it.
    is_in_window: bool,
    text: &'static Texts,
}

pub async fn member_case(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (id, tab) = match in_path {
        Ok(Path(InPath { user_id, tab })) if is_discord_id(&user_id) => (user_id, tab),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = request.query().unwrap_or_default();
    show(&engine, &visit, request, id, tab, asked).await
}

/// The file, or its part when a tab of the page or a write asks for it.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    id: String,
    tab: Option<String>,
    asked: Asked,
) -> Result<Response, Failure> {
    let is_in_window = is_in_window(&request.headers);
    let is_part = is_from_htmx(&request.headers) && !is_in_window;
    let read_file = member_file::read(
        visit.engine(),
        visit.member.clone(),
        Path((visit.guild_id().to_string(), id.clone())),
        Query(member_file::Asked::default()),
    );
    // The window over another page takes the whole page, though htmx asks for it.
    let frame = async {
        let loaded = if is_part {
            let state = page_frame::load_state(engine, &visit.member).await?;
            state.map(|state| (None, state))
        } else {
            let whole = page_frame::load(engine, &visit.member, PATH).await?;
            whole.map(|(shell, state)| (Some(shell), state))
        };
        Ok::<_, Failure>(loaded)
    };
    let (shell, zone, file, layout) = tokio::join!(
        frame,
        visit.timezone(engine),
        read_long_answer_or_why::<CaseFile>(read_file),
        read_answer::<LayoutAnswer>(sheet_layout::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let is_unknown = matches!(&file, Err(refusal) if refusal.status == StatusCode::NOT_FOUND);
    let file = file.ok();
    let name = file
        .as_ref()
        .and_then(|file| file.profile.as_ref())
        .and_then(Profile::name)
        .map_or_else(|| text("mb_member_fallback"), str::to_string);
    let sheet = link_to(visit.guild_id(), &format!("{PATH}/{id}"));
    let here = format!("{sheet}/case");
    let content = match &file {
        None => None,
        Some(file) => {
            let files = MemberFiles::of(visit, &state);
            let case = Case {
                visit,
                state: &state,
                file,
                files: &files,
                zone: &zone,
                id: &id,
                name: &name,
                here: &here,
                may_moderate: state.may_settle("members", visit.member.access),
            };
            Some(Box::pin(case.content(engine, tab.as_deref(), asked, layout)).await?)
        }
    };
    // The scripts and the styles of the staff's tab only come with its page, which
    // also says why there is no file.
    let opened = content.as_ref().map(|content| content.tab);
    let was_staff = OpenedCase::of(visit, &request).is_some_and(|case| case.is_staff());
    if is_part && opened.is_none_or(|tab| tab == Tab::Staff.id() && !was_staff) {
        let tab = opened.map(|tab| format!("/{tab}")).unwrap_or_default();
        return Ok(leaving_for(&request, &format!("{here}{tab}")));
    }
    let page = CasePage {
        sheet,
        here,
        name,
        content,
        is_unknown,
        is_in_window,
        text: kept_texts(texts::TEXTS),
        id,
    };
    let template = if is_part { PART } else { TEMPLATE };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "page",
        &page,
    ))
}
