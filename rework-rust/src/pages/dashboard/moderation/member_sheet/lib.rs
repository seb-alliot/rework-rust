//! `/dashboard/{guild_id}/members/{user_id}`: the sheet of a member, as
//! `MemberProfile.svelte`. Who they are in its column, four sections beside it,
//! by `?section=`. Their detailed file is `member_case`.
mod activity;
pub mod case_file;
mod climate;
mod dates;
mod identity;
mod key_dates;
mod messages;
mod routes;
mod shown_sheet;
mod texts;
mod timeline;

pub use routes::routes;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use self::{
    case_file::CaseFile,
    shown_sheet::{Read, Sheet, sections},
    timeline::Timeline,
};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    layout::page_frame,
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use guild_members::member_file::{case, member_profile};
use server_analytics_frame::drawing::member_curve;
use tools::{
    answers::route_answers::{path_with, query_in, read_answer, read_long_answer_or_why},
    forms::htmx_forms::{is_from_htmx, leaving_for},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/member_sheet.html";
/// The section picked alone.
const PART: &str = "pages/dashboard/moderation/_member_sheet_content.html";
/// The timeline alone, to add under the one already shown.
const TIMELINE_PART: &str = "pages/dashboard/moderation/member_sheet_timeline.html";
const PATH: &str = "/members";
const SUMMARY: &str = "summary";
const TIMELINE: &str = "timeline";
const MESSAGES: &str = "messages";
const RELATIONS: &str = "relations";
const PROFILE: &str = "profile";
const SECTIONS: [(&str, &str); 5] = [
    (SUMMARY, "mcm_tab_summary"),
    (TIMELINE, "mp_timeline_title"),
    // For who moderates: what the members wrote.
    (MESSAGES, "mp_messages"),
    (RELATIONS, "fiche_tab_relations"),
    (PROFILE, "fiche_group_profile"),
];

#[derive(Deserialize)]
pub struct InPath {
    user_id: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    section: Option<String>,
    /// Of the timeline: its category, and the date it stops at.
    category: Option<String>,
    before: Option<String>,
    /// Asks for the timeline alone.
    part: Option<String>,
    /// How the curve is drawn.
    #[serde(flatten)]
    curve: member_curve::Asked,
}

/// What `pages/dashboard/moderation/member_sheet.html` shows.
#[derive(Serialize)]
struct SheetPage {
    id: String,
    back: String,
    /// `None` when they aren't known, or can't be read.
    sheet: Option<Sheet>,
    /// Said in place of the sheet.
    why_not: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct TimelinePart {
    timeline: Timeline,
    text: &'static Texts,
}

pub async fn member_sheet(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let user_id = match in_path {
        Ok(Path(InPath { user_id })) if is_discord_id(&user_id) => user_id,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked: Asked = request.query().unwrap_or_default();
    let here = link_to(visit.guild_id(), &format!("{PATH}/{user_id}"));
    if asked.part.is_some() {
        let zone = visit.timezone(&engine).await?;
        let part = TimelinePart {
            timeline: Timeline::ask(&visit, &user_id, &asked, &here, &zone).await,
            text: kept_texts(texts::TEXTS),
        };
        return Ok(visit.show_part(TIMELINE_PART, "sheet", &part).await);
    }

    let reads_messages = visit.member.access.can_moderate();
    let section = sections(reads_messages)
        .map(|(id, _)| *id)
        .find(|id| asked.section.as_deref() == Some(*id))
        .unwrap_or(SUMMARY);
    let zone = visit.timezone(&engine).await?;
    let summary_path = format!(
        "{PATH}/{user_id}/summary?days=90&tz={}",
        runique::urlencoding::encode(zone.name())
    );
    let file = case::read(
        visit.engine(),
        visit.member.clone(),
        Path((visit.guild_id().to_string(), user_id.clone())),
        // The page asks for the banner once shown: see `Identity::banner_from`.
        Query(case::Asked {
            banner: "later".to_string(),
        }),
    );
    let (shell, file, answer) = tokio::join!(
        page_frame::load_asked(&engine, &visit.member, PATH, &request.headers),
        read_long_answer_or_why::<CaseFile>(file),
        read_answer::<activity::Answer>(async {
            member_profile::read_summary(
                visit.engine(),
                visit.member.clone(),
                path_with("user_id", &user_id)?,
                query_in(&summary_path)?,
            )
            .await
        }),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (sheet, why_not) = match file {
        Err(refusal) if refusal.status == StatusCode::NOT_FOUND => {
            (None, text("mp_not_found_desc"))
        }
        Err(_) => (None, text("mp_load_error")),
        Ok(file) => {
            let timeline = if section == TIMELINE {
                Some(Timeline::ask(&visit, &user_id, &asked, &here, &zone).await)
            } else {
                None
            };
            let sheet = Sheet::of(
                file,
                answer.unwrap_or_default(),
                timeline,
                asked.curve,
                &Read {
                    user_id: &user_id,
                    guild_id: visit.guild_id(),
                    here: &here,
                    section,
                    reads_messages,
                    may_moderate: state.may_settle("members", visit.member.access),
                    files: &MemberFiles::of(&visit, &state),
                    zone: &zone,
                },
            );
            (Some(sheet), String::new())
        }
    };
    let page = SheetPage {
        back: link_to(visit.guild_id(), PATH),
        id: user_id,
        sheet,
        why_not,
        text: kept_texts(texts::TEXTS),
    };
    let template = match (&page.sheet, is_from_htmx(&request.headers)) {
        (Some(_), true) => PART,
        // The page says why there is no sheet.
        (None, true) => {
            let address = format!("{here}?section={section}");
            return Ok(leaving_for(&request, &address));
        }
        _ => TEMPLATE,
    };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "page",
        &page,
    ))
}
