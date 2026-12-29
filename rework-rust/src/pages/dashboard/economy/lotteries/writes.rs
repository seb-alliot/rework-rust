//! What the page of the lotteries changes: the routes of the lotteries write it, on Discord
//! too.
use runique::chrono::NaiveDateTime;
use runique::chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, form::FIELD_TIME, show};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use dashboard_frame::{
    economy::page_writes::{
        answer_at_once, answer_of_write, instant_in, saying_if_any, sent_form_values,
    },
    visit::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
};
use guild_core::access::Own;
use guild_lotteries::{
    self as routes, cancelling, drafts,
    drawing::{self, another_winner},
    formulaires::LotteryDetails,
    prize_payout, publishing, requests,
};
use tools::{
    answers::route_answers::{path_of, path_with},
    forms::htmx_forms::{check_action, moved_to},
    writing::translated_texts::text,
};

/// `POST /lotteries/save/{lottery_id}`, `new` for one more.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let zone = visit.timezone(&engine).await?;
    let id = request.get_path("lottery_id").unwrap_or("new");
    let is_new = id == "new";
    let saved = match sent_form_values::<LotteryDetails>(&request).await {
        Ok(sent) => keep(&visit, id, with_end(sent, &zone)).await,
        Err(failure) => Err(failure),
    };
    let said = text(if is_new {
        "api_ok_create_lottery"
    } else {
        "api_ok_update_lottery"
    });
    let opened = OpenedPage::of(&visit, &request, PATH);
    let asked = opened.asked::<Asked>().closed();
    let opened = if saved.is_ok() {
        opened.asking(asked.tab.asks())
    } else {
        opened
    };
    if let Some(answer) = answer_at_once(&request, &opened, saved.err(), &said).await {
        return Ok(answer);
    }
    let address = opened.address();
    let part = show(&engine, &visit, request, &asked).await?;
    Ok(moved_to(saying_if_any(part, &said), &address))
}

/// `sent`, its end written on the clock of the server. An open lottery keeps the one it
/// has unless another is written: it may already be too close.
fn with_end(mut sent: Value, zone: &Tz) -> Value {
    let Some(fields) = sent.as_object_mut() else {
        return sent;
    };
    let shown = fields.remove("shownEnd");
    let written = fields.remove("endsAt");
    if written == shown {
        return sent;
    }
    let end = written
        .as_ref()
        .and_then(Value::as_str)
        .and_then(|end| NaiveDateTime::parse_from_str(end, FIELD_TIME).ok())
        .and_then(|end| instant_in(zone, end))
        .map(|end| iso_date(&end.naive_utc()));
    // What isn't a date is refused with the reason of the route.
    fields.insert("endsAt".to_string(), json!(end.unwrap_or_default()));
    sent
}

async fn keep(visit: &Visit, id: &str, lottery: Value) -> Result<(), Failure> {
    let engine = visit.engine();
    let member = Own(visit.member.clone());
    let body = JsonBody(lottery);
    let saved = if id == "new" {
        answer_of_write(drafts::create(engine, member, body)).await
    } else {
        let lottery = path_with("lottery_id", id)?;
        answer_of_write(drafts::change(engine, member, lottery, body)).await
    };
    saved.map(drop)
}

/// `POST /lotteries/{lottery_id}/{deed}`: what a button of a lottery does.
pub async fn act_on_lottery(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("lottery_id").unwrap_or_default();
    let deed = request.get_path("deed").unwrap_or_default();
    let lottery = path_with("lottery_id", id)?;
    let member = Own(visit.member.clone());
    let own = visit.engine();
    let (done, said) = match deed {
        "publish" => {
            let published = answer_of_write(publishing::publish(own, member, lottery)).await;
            (published, "api_ok_publish_lottery")
        }
        "draw" => {
            let drawn = answer_of_write(drawing::draw(own, member, lottery)).await;
            (drawn, "api_ok_draw_lottery")
        }
        "cancel" => {
            let cancelled = answer_of_write(cancelling::cancel(own, member, lottery)).await;
            (cancelled, "api_ok_cancel_lottery")
        }
        "retry-prizes" => {
            let tried = answer_of_write(prize_payout::retry(own, member, lottery)).await;
            (tried, "api_ok_retry_lottery_prizes")
        }
        "delete" => {
            let removed = answer_of_write(routes::remove(own, member, lottery)).await;
            (removed, "api_ok_delete_lottery")
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, done, said).await
}

/// `POST /lotteries/{lottery_id}/winners/{winner_id}/{deed}`
pub async fn act_on_winner(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("lottery_id").unwrap_or_default();
    let winner = request.get_path("winner_id").unwrap_or_default();
    let member = Own(visit.member.clone());
    let named = path_of(json!({ "lottery_id": id, "winner_id": winner }))?;
    let (done, said) = match request.get_path("deed") {
        Some("delivered") => {
            let given = answer_of_write(routes::deliver(visit.engine(), member, named)).await;
            (given, "api_ok_lottery_prize_delivered")
        }
        Some("reroll") => {
            let drawn = another_winner::draw_again(visit.engine(), member, named);
            let drawn = answer_of_write(drawn).await;
            (drawn, "api_ok_lottery_reroll")
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, done, said).await
}

/// `POST /lotteries/{lottery_id}/requests/{request_id}/{deed}`: a ticket paid outside
/// Discord, accepted or not.
pub async fn act_on_request(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("lottery_id").unwrap_or_default();
    let asked = request.get_path("request_id").unwrap_or_default();
    let (decision, said) = match request.get_path("deed") {
        Some("accept") => ("accept", "api_ok_accept_lottery_request"),
        Some("reject") => ("reject", "api_ok_reject_lottery_request"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let member = Own(visit.member.clone());
    let named = json!({ "lottery_id": id, "request_id": asked, "decision": decision });
    let decided = requests::decide(visit.engine(), member, path_of(named)?);
    let done = answer_of_write(decided).await;
    answer(&engine, &visit, request, done, said).await
}

/// The list the button is in, which says `said`; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let said = text(said);
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Some(answer) = answer_at_once(&request, &opened, done.err(), &said).await {
        return Ok(answer);
    }
    let part = show(engine, visit, request, &opened.asked()).await?;
    Ok(saying_if_any(part, &said))
}
