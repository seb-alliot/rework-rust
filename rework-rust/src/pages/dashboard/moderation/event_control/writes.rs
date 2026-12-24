//! What the page changes. The bot moves a quiz forward and ends an event, which it
//! says on Discord; the registrations and the tournament are only in the database.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, address_of, event_in, query_of, show};
use base::{
    bot::relay::Refusal,
    common::web::{request::JsonBody, response::Failure},
};
use guild_events::{
    formulaires::{MatchScore, SeedSwap},
    registrations, tournament,
};
use pages_core::dashboard::{
    moderation::answers::from_bot,
    shared::{
        answers::route_answers::{path_of, path_with, read_answer_or_why},
        forms::htmx_forms::{
            check_action, check_token, is_from_htmx, leaving_for, moved_to, refused, why_refused,
            with_failure_message,
        },
        page::{member_visit::Visit, page_links::link_to},
        writing::translated_texts::text,
    },
};

type AskedTab = Result<Query<Asked>, QueryRejection>;

/// `POST /events/control/{event_id}/{change}`: `next`, `prev` or `finish` for the
/// event; `draw`, `shuffle` or `reset` for the tree of a tournament.
pub async fn change_event(
    Extension(engine): Extension<AEngine>,
    asked: AskedTab,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let Query(mut asked) = asked.unwrap_or_default();
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let changed = match request.get_path("change") {
        Some(step @ ("next" | "prev" | "finish")) => {
            let path = format!("{PATH}/{event_id}/{step}");
            let answer = visit.send_to_bot(Method::POST, &path, &json!({})).await;
            answer.map(|answer| match (step, answer["status"].as_str()) {
                ("prev", _) => Some("evc_prev_question_toast"),
                ("finish", _) => Some("evc_event_finished_toast"),
                // The quiz ends after its last question: back to the events.
                (_, Some("completed")) => {
                    asked.tab = None;
                    None
                }
                (_, Some("next_question_launched")) => Some("evc_next_question_toast"),
                _ => Some(""),
            })
        }
        Some(order @ ("draw" | "shuffle")) => {
            asked.tab = Some("board".to_string());
            let drawn = draw(&visit, &event_id, order == "shuffle").await;
            drawn.map(|_| Some("tn_generated_toast"))
        }
        Some("reset") => {
            asked.tab = Some("registrations".to_string());
            let reset = read_answer_or_why::<Value>(async {
                let path = path_with("event_id", &event_id)?;
                let nothing = JsonBody(Value::Null);
                tournament::reset(visit.engine(), visit.member.clone(), path, nothing).await
            });
            reset.await.map(|_| Some("tn_reset_toast"))
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    match changed {
        Err(refusal) => refuse(&visit, &request, &event_id, asked, from_bot(refusal)).await,
        Ok(None) => {
            success!(request.notices => text("evc_event_finished_toast"));
            Ok(leaving_for(&request, &link_to(visit.guild_id(), PATH)))
        }
        Ok(Some(said)) => show_page_again(&engine, &visit, request, asked, said).await,
    }
}

/// Sets the seeds, in a drawn order or in that of the registrations.
async fn draw(visit: &Visit, event_id: &str, shuffle: bool) -> Result<Value, Refusal> {
    read_answer_or_why(async {
        let path = path_with("event_id", event_id)?;
        let sent = JsonBody(json!({ "shuffle": shuffle }));
        tournament::generate(visit.engine(), visit.member.clone(), path, sent).await
    })
    .await
}

/// `POST /events/control/{event_id}/registrations/{user_id}/delete`
pub async fn remove_registration(
    Extension(engine): Extension<AEngine>,
    asked: AskedTab,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let named = json!({
        "event_id": event_in(&request),
        "user_id": request.get_path("user_id"),
    });
    let removed = read_answer_or_why::<Value>(async {
        registrations::remove(visit.engine(), visit.member.clone(), path_of(named)?).await
    });
    let removed = removed.await.map(|_| "evc_reg_removed_toast");
    answer(&engine, &visit, request, asked, removed).await
}

/// `POST /events/control/{event_id}/seeds/{seed}`: two of them trade their places.
pub async fn swap_seeds(
    Extension(engine): Extension<AEngine>,
    asked: AskedTab,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let form = request.form::<SeedSwap>(SeedSwap::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let Query(asked) = asked.unwrap_or_default();
            let why = why_refused(form.forms());
            return refuse(&visit, &request, &event_id, asked, why).await;
        }
    };
    let seeds = JsonBody(json!({
        "seedA": request.get_path("seed"),
        "seedB": form.other(),
    }));
    let swapped = read_answer_or_why::<Value>(async {
        let path = path_with("event_id", &event_id)?;
        tournament::swap(visit.engine(), visit.member.clone(), path, seeds).await
    });
    let swapped = swapped.await.map(|_| "tn_seeds_swapped");
    answer(&engine, &visit, request, asked, swapped).await
}

/// The match an address names, as the routes of the tournament read it.
fn match_in(request: &Page) -> Value {
    json!({
        "event_id": event_in(request),
        "stage": request.get_path("stage"),
        "round": request.get_path("round"),
        "position": request.get_path("position"),
    })
}

/// `POST /events/control/{event_id}/matches/{stage}/{round}/{position}`: its score.
pub async fn save_match(
    Extension(engine): Extension<AEngine>,
    asked: AskedTab,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let form = request.form::<MatchScore>(MatchScore::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let Query(asked) = asked.unwrap_or_default();
            let why = why_refused(form.forms());
            return refuse(&visit, &request, &event_id, asked, why).await;
        }
    };
    let (named, sent) = (match_in(&request), JsonBody(form.body(&request)));
    let saved = read_answer_or_why::<Value>(async {
        tournament::report(visit.engine(), visit.member.clone(), path_of(named)?, sent).await
    });
    let saved = saved.await.map(|_| "tn_score_saved_toast");
    answer(&engine, &visit, request, asked, saved).await
}

/// `POST /events/control/{event_id}/matches/{stage}/{round}/{position}/clear`
pub async fn clear_match(
    Extension(engine): Extension<AEngine>,
    asked: AskedTab,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let named = match_in(&request);
    let cleared = read_answer_or_why::<Value>(async {
        tournament::clear(visit.engine(), visit.member.clone(), path_of(named)?).await
    });
    let cleared = cleared.await.map(|_| "");
    answer(&engine, &visit, request, asked, cleared).await
}

async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: AskedTab,
    written: Result<&'static str, Refusal>,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    match written {
        Ok(said) => show_page_again(engine, visit, request, asked, said).await,
        Err(refusal) => {
            let event_id = event_in(&request).unwrap_or_default();
            refuse(visit, &request, &event_id, asked, from_bot(refusal)).await
        }
    }
}

async fn refuse(
    visit: &Visit,
    request: &Page,
    event_id: &str,
    asked: Asked,
    why: Failure,
) -> Result<Response, Failure> {
    let page = address_of(visit.guild_id(), event_id);
    let page = page + &query_of(asked.tab.as_deref());
    Ok(refused(request, why, &page).await)
}

/// The page once it is written, at the tab `asked`. `said`: the name of what to
/// say, empty for nothing.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
    said: &str,
) -> Result<Response, Failure> {
    let event_id = event_in(&request).unwrap_or_default();
    let page = address_of(visit.guild_id(), &event_id);
    let page = page + &query_of(asked.tab.as_deref());
    let said = (!said.is_empty()).then(|| text(said));
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&page).into_response());
    }
    let part = show(engine, visit, request, asked).await?;
    let part = moved_to(part, &page);
    Ok(match said {
        Some(said) => with_failure_message(part, &said),
        None => part,
    })
}
