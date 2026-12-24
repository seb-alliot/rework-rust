//! The drops that fell, and who won them.
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, PATH, texts::TEXTS};
use crate::{
    history::{History, WinnerChip},
    saved::{HistoryAnswer, WinnersAnswer},
};
use base::{bot::relay::Refusal, common::web::response::Failure};
use guild_drops as drops;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::{
            refusal_texts,
            route_answers::{path_with, query_in, read_answer, read_answer_or_why},
        },
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, texts},
    },
};

pub(super) const HISTORY: &str = "pages/dashboard/leveling/_drops_history.html";

/// The rows to add to it.
pub(super) const OLDER: &str = "pages/dashboard/leveling/_drops_older.html";

const WINNERS: &str = "pages/dashboard/leveling/_drops_winners.html";

/// The parts of the page the history is asked for: `components/drops/history.html`.
pub(super) const HISTORY_ID: &str = "drops-history";

pub(super) const OLDER_ID: &str = "drops-history-more";

/// What `pages/dashboard/leveling/_drops_history.html` and `_drops_older.html` show.
#[derive(Serialize)]
struct HistoryPart {
    history: History,
    text: Texts,
}

/// What `pages/dashboard/leveling/_drops_winners.html` shows.
#[derive(Serialize)]
struct WinnersPart {
    drop_id: String,
    /// They can't be read.
    has_failed: bool,
    winners: Vec<WinnerChip>,
    text: Texts,
}

/// The drops `asked` for.
pub(super) async fn read_history(visit: &Visit, asked: &Asked) -> Result<HistoryAnswer, Refusal> {
    let mut query = Vec::new();
    if let Some(kind) = asked.kind() {
        query.push(format!("type={kind}"));
    }
    if let Some(before) = &asked.before {
        query.push(format!("before={}", urlencoding::encode(before)));
    }
    let path = format!("{PATH}/history?{}", query.join("&"));
    read_answer_or_why::<HistoryAnswer>(async {
        drops::history::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
    })
    .await
}

pub(super) async fn show_history(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    template: &str,
) -> Result<Response, Failure> {
    let (shell, zone, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_history(visit, asked),
    );
    if shell?.is_none() {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let zone = zone?;
    // What is shown stays, and the page says why it went wrong.
    let answer = match answer {
        Ok(answer) => answer,
        Err(refusal) => {
            let status = refusal.status;
            let why = match status {
                StatusCode::GATEWAY_TIMEOUT => refusal_texts::too_long(),
                _ => refusal_texts::refusal_text(refusal),
            };
            return Err(Failure::refused(status, &why));
        }
    };
    let here = link_to(visit.guild_id(), PATH);
    let part = HistoryPart {
        history: History::of(&answer.drops, answer.has_more, &asked.place(&here), &zone),
        text: texts(TEXTS),
    };
    Ok(render_page(request, template, None, "part", &part))
}

pub(super) async fn show_winners(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    drop_id: &str,
) -> Result<Response, Failure> {
    let (shell, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<WinnersAnswer>(async {
            let drop_id = path_with("drop_id", drop_id)?;
            drops::winners::read(visit.engine(), visit.member.clone(), drop_id).await
        }),
    );
    if shell?.is_none() {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let part = WinnersPart {
        drop_id: drop_id.to_owned(),
        has_failed: answer.is_none(),
        winners: answer
            .map(|answer| answer.winners.into_iter().map(WinnerChip::of).collect())
            .unwrap_or_default(),
        text: texts(TEXTS),
    };
    Ok(render_page(request, WINNERS, None, "part", &part))
}
