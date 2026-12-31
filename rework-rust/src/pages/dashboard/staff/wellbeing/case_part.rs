//! A case opened over the page.
use runique::{http::request::Request as Page, prelude::*};

use super::{CASE, PART, SIGN_IN_AGAIN, person_part::written_with, texts::TEXTS};
use crate::{
    cases::{
        case_content::Held,
        case_file::{self, CaseFile},
        case_list::Row,
    },
    saved::{OpenedCase, Resources, Status},
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use guild_wellbeing as wellbeing;
use tools::{
    answers::route_answers::{path_with, query_in, read_answer, read_answer_or_why},
    writing::translated_texts::{Texts, texts},
};

/// What `pages/dashboard/staff/wellbeing_case.html` shows: the case the script
/// opened, and its line of the list as it is now.
#[derive(Serialize)]
struct CasePart<'a> {
    file: Option<CaseFile<'a>>,
    row: Option<Row<'a>>,
    /// The member must sign in again before a case shows.
    must_sign_in_again: bool,
    text: Texts,
}

/// The case the script opens; its route writes the opening down.
pub(super) async fn opened_case(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    id: &str,
) -> Result<Response, Failure> {
    let (state, zone, status, opened, resources) = tokio::join!(
        page_frame::load_state(engine, &visit.member),
        visit.timezone(engine),
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer_or_why::<OpenedCase>(async {
            let (case, wanted) = (path_with("case_id", id)?, query_in("/case")?);
            let (engine, member) = (visit.engine(), visit.member.clone());
            wellbeing::cases::reading::opened_case::read(engine, member, case, wanted).await
        }),
        read_answer::<Resources>(wellbeing::setup::help::read_resources(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some(state) = state? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let must_sign_in_again = matches!(
        &opened,
        Err(refusal) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
    );
    let read = status.zip(opened.ok());
    let (written, named) = match &read {
        Some((status, opened)) => {
            let mentioned = case_file::mentioned(opened);
            tokio::join!(
                written_with(visit, status, opened),
                named_members::members(visit, &mentioned),
            )
        }
        None => Default::default(),
    };
    let (team, pool) = &written;
    let files = MemberFiles::of(visit, &state);
    let (file, row) = read
        .as_ref()
        .map(|(status, opened)| {
            let held = Held {
                status,
                custom: status.words(),
                files: &files,
                zone: &zone,
                has_resources: resources.is_some_and(|answer| !answer.resources.is_empty()),
                viewer: visit.member.session.user_id.as_str(),
                team: team.as_ref().map_or(&[], |team| &team.members),
                pool: pool.as_ref(),
                named: &named,
            };
            (
                CaseFile::of(visit.guild_id(), opened, &held),
                case_file::case_row(opened, &held),
            )
        })
        .unzip();
    let part = CasePart {
        file,
        row,
        must_sign_in_again,
        text: texts(TEXTS),
    };
    Ok(render_page(request, CASE, None, PART, &part))
}
