//! `/dashboard/{guild_id}/wellbeing`: the follow-up cell, whose confidential
//! cases only its members read, and the direction under an emergency access
//! that is written down.
mod case_part;
mod cases;
mod cell_answers;
mod cell_home;
mod cell_review;
mod confidential_lists;
mod emergency;
mod people;
mod person_part;
mod review_part;
mod routes;
mod saved;
mod setup;
mod tabs;
mod texts;
mod writes;

use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use base::common::web::response::Failure;
use case_part::opened_case;
use cases::case_board::Board;
use cell_home::{Cell, cell_figures};
use confidential_lists::{list, read_bin, show_bin, signals_of};
use guild_wellbeing as wellbeing;
use pages_core::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        answers::route_answers::{read_answer, read_answer_or_why},
        page::{member_visit::Visit, page_links::link_to},
        people::shown_members::MemberFiles,
        writing::translated_texts::{Texts, texts},
    },
};
use person_part::person_file;
use review_part::review;
use saved::{DistressSignals, EntrustedCases, Status, Team};
use writes::*;

pub use routes::routes;
pub use setup::lines::{entrusted_case, new_plan_task, new_resource, new_word};

const TEMPLATE: &str = "pages/dashboard/staff/wellbeing.html";

const CASE: &str = "pages/dashboard/staff/wellbeing_case.html";

const PROFILE: &str = "pages/dashboard/staff/wellbeing_profile.html";

const LIST: &str = "pages/dashboard/staff/wellbeing_list.html";

const SIGNALS: &str = "pages/dashboard/staff/wellbeing_signals.html";

const BIN: &str = "pages/dashboard/staff/wellbeing_bin.html";

const REVIEW: &str = "pages/dashboard/staff/wellbeing_review.html";

const PATH: &str = "/wellbeing";

const MODULE: &str = "wellbeing";

/// What the templates call the page, and a part of it.
const NAME: &str = "wellbeing";

const PART: &str = "part";

/// The bot's refusal of a session opened too long ago to read the cases.
const SIGN_IN_AGAIN: &str = "WELLBEING_REAUTH";

#[derive(Default, Deserialize)]
pub struct Asked {
    /// A case to open on arrival.
    case: Option<String>,
    /// Someone whose file to open on arrival.
    profile: Option<String>,
    /// The tab to arrive on.
    tab: Option<String>,
    /// A part of the page, for its script: `case` with `open`, `profile` with
    /// `subject`, `bin`, `review`, `list` or `signals`.
    part: Option<String>,
    /// The case the script opens.
    open: Option<String>,
    /// The member whose file of notes the script opens.
    subject: Option<String>,
}

/// What `pages/dashboard/staff/wellbeing.html` shows.
#[derive(Serialize)]
struct WellbeingPage {
    is_off: bool,
    modules: String,
    /// The bot didn't say where the cell stands.
    has_failed: bool,
    /// `None` too for who the bot keeps out of it.
    cell: Option<Cell>,
    text: Texts,
}

pub async fn wellbeing(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let asked = asked.map_or_else(|_| Asked::default(), |Query(asked)| asked);
    match (asked.part.as_deref(), asked.open.as_deref()) {
        (Some("case"), Some(id)) => return opened_case(&engine, visit, id).await,
        (Some("bin"), _) => return show_bin(&engine, visit).await,
        (Some("review"), _) => return review(visit).await,
        (Some("list"), _) => return list(&engine, visit).await,
        (Some("signals"), _) => {
            let part = signals_of(&engine, &visit).await?;
            return Ok(visit.show_part(SIGNALS, PART, &part).await);
        }
        _ => {}
    }
    if let (Some("profile"), Some(subject)) = (asked.part.as_deref(), asked.subject.as_deref()) {
        return person_file(&engine, visit, subject).await;
    }
    let Some((shell, page)) = page_of(&engine, &visit, &asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(visit.show(TEMPLATE, &shell, NAME, &page).await)
}

/// The page, with what surrounds it; `None` for a server that isn't there.
async fn page_of(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
) -> Result<Option<(Shell, WellbeingPage)>, Failure> {
    let (shell, zone, status) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer_or_why::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let is_off = state.is_off(MODULE);
    let has_failed = !is_off
        && status
            .as_ref()
            .is_err_and(|refusal| refusal.status != StatusCode::FORBIDDEN);
    let cell = match status {
        Ok(status) if !is_off => {
            let files = MemberFiles::of(visit, &state);
            Some(cell_figures(visit, &files, &zone, status, asked).await)
        }
        _ => None,
    };
    let page = WellbeingPage {
        is_off,
        modules: link_to(visit.guild_id(), "/modules"),
        has_failed,
        cell,
        text: texts(texts::TEXTS),
    };
    Ok(Some((shell, page)))
}

/// What the page offers to who writes in the cases: the members of the cell a
/// new case may be given to, and what waits above the cases. The bot answers
/// the last two only once the cases are open to the member.
async fn written_from(
    visit: &Visit,
    status: &Status,
) -> (
    Option<Team>,
    Option<DistressSignals>,
    Option<EntrustedCases>,
) {
    if !(status.enabled && status.can_write_cases) {
        return (None, None, None);
    }
    let waiting = async {
        if status.has_case_access {
            tokio::join!(
                read_answer::<DistressSignals>(wellbeing::setup::help::read_signals(
                    visit.engine(),
                    visit.member.clone()
                )),
                read_answer::<EntrustedCases>(wellbeing::cases::network_cases::read(
                    visit.engine(),
                    visit.member.clone()
                )),
            )
        } else {
            (None, None)
        }
    };
    let (team, (signals, entrusted)) = tokio::join!(
        read_answer::<Team>(wellbeing::people::team::read(
            visit.engine(),
            visit.member.clone(),
            visit.request_to("/wellbeing/team")
        )),
        waiting
    );
    (team, signals, entrusted)
}
