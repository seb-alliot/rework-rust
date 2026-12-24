//! What the page of the lotteries changes. A draft and a prize the staff gave are only
//! in the database; the bot does the rest on Discord.
use chrono::NaiveDateTime;
use chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, form::FIELD_TIME, show};
use base::common::{
    web::{request::JsonBody, response::Failure},
    writing::format::iso_date,
};
use guild_core::access::Own;
use guild_lotteries::{self as routes, drafts, formulaires::LotteryDetails};
use pages_core::dashboard::{
    economy::page_writes::{
        answer_at_once, answer_of_write, ask_bot_to_change, instant_in, saying_if_any,
        sent_form_values,
    },
    shared::{
        answers::route_answers::{path_of, path_with},
        forms::htmx_forms::{check_action, moved_to},
        page::{
            member_visit::{OwnVisit, Visit},
            opened_page::OpenedPage,
        },
        writing::translated_texts::text,
    },
};

/// `POST /lotteries/save/{lottery_id}`, `new` for one more. The button that sends an
/// open lottery has the bot's token.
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
    let part = show(&engine, &visit, request, asked).await?;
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
    if id == "new" {
        let member = Own(visit.member.clone());
        let created = drafts::create(engine, member, JsonBody(lottery));
        return answer_of_write(created).await.map(drop);
    }
    let Extension(engine) = engine;
    let saved = if drafts::is_open(&engine.db, &visit.member, id).await? {
        let path = format!("/lotteries/{}", urlencoding::encode(id));
        ask_bot_to_change(visit, Method::PUT, &path, &lottery).await
    } else {
        answer_of_write(drafts::change_draft(&engine, &visit.member, id, lottery)).await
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
    let said = match deed {
        "publish" => "api_ok_publish_lottery",
        "draw" => "api_ok_draw_lottery",
        "cancel" => "api_ok_cancel_lottery",
        "retry-prizes" => "api_ok_retry_lottery_prizes",
        "delete" => "api_ok_delete_lottery",
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let done = if deed == "delete" {
        let member = Own(visit.member.clone());
        let lottery = path_with("lottery_id", id)?;
        answer_of_write(routes::remove(visit.engine(), member, lottery)).await
    } else {
        ask_bot(&visit, &[id, deed]).await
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
    let (done, said) = match request.get_path("deed") {
        Some("delivered") => {
            let member = Own(visit.member.clone());
            let named = path_of(json!({ "lottery_id": id, "winner_id": winner }))?;
            let given = answer_of_write(routes::deliver(visit.engine(), member, named)).await;
            (given, "api_ok_lottery_prize_delivered")
        }
        Some("reroll") => {
            let drawn = ask_bot(&visit, &[id, "winners", winner, "reroll"]).await;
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
    let (deed, said) = match request.get_path("deed") {
        Some("accept") => ("accept", "api_ok_accept_lottery_request"),
        Some("reject") => ("reject", "api_ok_reject_lottery_request"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let done = ask_bot(&visit, &[id, "requests", asked, deed]).await;
    answer(&engine, &visit, request, done, said).await
}

async fn ask_bot(visit: &Visit, parts: &[&str]) -> Result<Value, Failure> {
    let parts: Vec<_> = parts.iter().map(|part| urlencoding::encode(part)).collect();
    let path = format!("/lotteries/{}", parts.join("/"));
    ask_bot_to_change(visit, Method::POST, &path, &json!({})).await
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
    let part = show(engine, visit, request, opened.asked()).await?;
    Ok(saying_if_any(part, &said))
}
