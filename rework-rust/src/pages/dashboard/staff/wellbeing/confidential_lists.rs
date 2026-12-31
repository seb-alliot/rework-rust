//! The lists read apart: the cases, the signals and the bin.
use runique::{http::request::Request as Page, prelude::*};

use super::{BIN, LIST, PART, PATH, SIGNALS, texts::TEXTS};
use crate::{
    cases::case_list::{self, Binned, CaseList},
    people::{distress_signals::Signals, profiles::People},
    saved::{Cases, DistressSignals, Profiles, Status},
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_wellbeing as wellbeing;
use tools::{
    answers::route_answers::{query_in, read_answer},
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};

/// What `pages/dashboard/staff/wellbeing_bin.html` shows.
#[derive(Serialize)]
struct BinPart<'a> {
    /// The cases of the bin couldn't be read.
    has_failed: bool,
    binned: Vec<Binned<'a>>,
    here: String,
    text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_list.html` shows: the lines read again
/// once a case is added, or once the steps of the board changed.
#[derive(Serialize)]
struct ListPart<'a> {
    list: CaseList<'a>,
    people: Option<People<'a>>,
    text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_signals.html` shows.
#[derive(Serialize)]
struct SignalsPart<'a> {
    waiting: Option<Signals<'a>>,
    here: String,
    text: Texts,
}

/// The cases the cell threw away, which it still puts back.
pub(super) async fn show_bin(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (zone, binned) = tokio::join!(
        visit.timezone(engine),
        read_answer::<Cases>(async {
            let wanted = query_in("/cases?trash=1")?;
            wellbeing::cases::reading::case_list::read(visit.engine(), visit.member.clone(), wanted)
                .await
        }),
    );
    let zone = zone?;
    let viewer = visit.member.session.user_id.as_str();
    let part = BinPart {
        has_failed: binned.is_none(),
        binned: binned.as_ref().map_or_else(Vec::new, |answer| {
            case_list::binned_cases(&answer.cases, viewer, &zone)
        }),
        here: link_to(visit.guild_id(), PATH),
        text: texts(TEXTS),
    };
    Ok(render_page(request, BIN, None, PART, &part))
}

/// The cases and the people as they are now, without opening any.
pub(super) async fn list(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (zone, status, cases, profiles) = tokio::join!(
        visit.timezone(engine),
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Cases>(async {
            let wanted = query_in("/cases")?;
            wellbeing::cases::reading::case_list::read(visit.engine(), visit.member.clone(), wanted)
                .await
        }),
        read_answer::<Profiles>(wellbeing::people::profiles::read(
            visit.engine(),
            visit.member.clone(),
        )),
    );
    let zone = zone?;
    let (Some(status), Some(Cases { cases })) = (status, cases) else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let custom = status.words();
    let viewer = visit.member.session.user_id.as_str();
    let part = ListPart {
        list: CaseList::of(&cases, &status, custom, viewer, None),
        people: profiles
            .as_ref()
            .map(|answer| People::of(&answer.profiles, &cases, custom, &zone, None)),
        text: texts(TEXTS),
    };
    Ok(render_page(request, LIST, None, PART, &part))
}

/// The distress signals nobody looked at yet.
pub(super) async fn show_signals(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (zone, signals) = tokio::join!(
        visit.timezone(engine),
        read_answer::<DistressSignals>(wellbeing::setup::help::read_signals(
            visit.engine(),
            visit.member.clone(),
        )),
    );
    let zone = zone?;
    let part = SignalsPart {
        waiting: signals
            .as_ref()
            .and_then(|answer| Signals::of(&answer.signals, &zone)),
        here: link_to(visit.guild_id(), PATH),
        text: texts(TEXTS),
    };
    Ok(render_page(request, SIGNALS, None, PART, &part))
}
