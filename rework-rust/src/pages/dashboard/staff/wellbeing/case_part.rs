//! A case opened over the page.
use runique::prelude::*;

use super::{CASE, PART, PATH, SIGN_IN_AGAIN, person_part::written_with, texts::TEXTS};
use crate::{
    cases::{
        case_file::{self, Around, CaseFile},
        case_list::Row,
    },
    saved::{Customization, OpenedCase, Resources, Status},
};
use base::common::web::response::Failure;
use guild_wellbeing as wellbeing;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_answer,
        page::member_visit::Visit,
        people::shown_members::MemberFiles,
        writing::translated_texts::{Texts, texts},
    },
};

/// What `pages/dashboard/staff/wellbeing_case.html` shows: the case the script
/// opened, and its line of the list as it is now.
#[derive(Serialize)]
struct CasePart {
    file: Option<CaseFile>,
    row: Option<Row>,
    /// The bot asks the member to sign in again before it shows a case.
    must_sign_in_again: bool,
    text: Texts,
}

/// The case the script opens, read from the bot which writes the opening down.
pub(super) async fn opened_case(
    engine: &AEngine,
    visit: Visit,
    id: &str,
) -> Result<Response, Failure> {
    let case = format!("/wellbeing/cases/{}", urlencoding::encode(id));
    let (shell, zone, status, opened, resources) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        visit.ask_bot_or_why::<OpenedCase>(&case),
        read_answer::<Resources>(wellbeing::setup::help::read_resources(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((_, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let must_sign_in_again = matches!(
        &opened,
        Err(refusal) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
    );
    let (file, row) = match (status, opened) {
        (Some(status), Ok(opened)) => {
            let files = MemberFiles::of(&visit, &state);
            let no_custom = Customization::default();
            let custom = status.customization.as_ref().unwrap_or(&no_custom);
            let viewer = visit.member.session.user_id.as_str();
            let (team, pool) = written_with(&visit, &status, &opened).await;
            let around = Around {
                status: &status,
                custom,
                files: &files,
                zone: &zone,
                has_resources: resources.is_some_and(|answer| !answer.resources.is_empty()),
                viewer,
                team: team.as_ref().map_or(&[][..], |team| &team.members[..]),
                pool: pool.as_ref(),
            };
            (
                Some(CaseFile::of(&visit, &opened, &around).await),
                Some(case_file::case_row(&opened, custom, viewer)),
            )
        }
        _ => (None, None),
    };
    let part = CasePart {
        file,
        row,
        must_sign_in_again,
        text: texts(TEXTS),
    };
    Ok(visit.show_part(CASE, PART, &part).await)
}
