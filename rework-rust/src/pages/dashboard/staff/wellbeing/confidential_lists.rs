//! The lists read apart: the cases, the signals and the bin.
use runique::prelude::*;

use super::{BIN, LIST, PART, PATH, texts::TEXTS};
use crate::{
    cases::case_list::{self, Binned, CaseList},
    people::{distress_signals::Signals, profiles::People},
    saved::{Cases, Customization, DistressSignals, Profiles, Status},
};
use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_wellbeing as wellbeing;
use tools::{
    answers::route_answers::read_answer,
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};

/// What `pages/dashboard/staff/wellbeing_bin.html` shows.
#[derive(Serialize)]
pub(super) struct BinPart {
    /// The bot didn't answer.
    has_failed: bool,
    binned: Vec<Binned>,
    here: String,
    pub(super) text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_list.html` shows: the lines read again
/// once a case is added, or once the steps of the board changed.
#[derive(Serialize)]
struct ListPart {
    list: CaseList,
    people: Option<People>,
    text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_signals.html` shows.
#[derive(Serialize)]
pub(super) struct SignalsPart {
    waiting: Option<Signals>,
    here: String,
    pub(super) text: Texts,
}

/// The cases the cell threw away, which it still puts back.
pub(super) async fn show_bin(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let part = read_bin(engine, &visit).await?;
    Ok(visit.show_part(BIN, PART, &part).await)
}

pub(super) async fn read_bin(engine: &AEngine, visit: &Visit) -> Result<BinPart, Failure> {
    let (zone, binned) = tokio::join!(
        visit.timezone(engine),
        visit.ask_bot::<Cases>("/wellbeing/cases?trash=1"),
    );
    let zone = zone?;
    let viewer = visit.member.session.user_id.as_str();
    Ok(BinPart {
        has_failed: binned.is_none(),
        binned: binned.map_or_else(Vec::new, |answer| {
            case_list::binned_cases(&answer.cases, viewer, &zone)
        }),
        here: link_to(visit.guild_id(), PATH),
        text: texts(TEXTS),
    })
}

/// The cases and the people as they are now, without opening any.
pub(super) async fn list(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let (zone, status, cases, profiles) = tokio::join!(
        visit.timezone(engine),
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        visit.ask_bot::<Cases>("/wellbeing/cases"),
        read_answer::<Profiles>(wellbeing::people::profiles::read(
            visit.engine(),
            visit.member.clone(),
        )),
    );
    let zone = zone?;
    let (Some(status), Some(Cases { cases })) = (status, cases) else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let no_custom = Customization::default();
    let custom = status.customization.as_ref().unwrap_or(&no_custom);
    let viewer = visit.member.session.user_id.as_str();
    let part = ListPart {
        list: CaseList::of(&cases, &status, custom, viewer, None),
        people: profiles.map(|answer| People::of(&answer.profiles, &cases, custom, &zone, None)),
        text: texts(TEXTS),
    };
    Ok(visit.show_part(LIST, PART, &part).await)
}

/// The distress signals nobody looked at yet.
pub(super) async fn signals_of(engine: &AEngine, visit: &Visit) -> Result<SignalsPart, Failure> {
    let zone = visit.timezone(engine).await?;
    let signals = read_answer::<DistressSignals>(wellbeing::setup::help::read_signals(
        visit.engine(),
        visit.member.clone(),
    ))
    .await;
    Ok(SignalsPart {
        waiting: signals.and_then(|answer| Signals::of(answer.signals, &zone)),
        here: link_to(visit.guild_id(), PATH),
        text: texts(TEXTS),
    })
}
