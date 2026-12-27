//! The doubloons of a member: `components/archipelago/purse.html`.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    success,
};

use super::{MODULE, PATH, page_texts::TEXTS};
use base_bot::relay::Refusal;
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::from_bot,
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use tools::{
    forms::htmx_forms::{check_token, is_from_htmx, refused, saved_form, sent_field},
    page::page_links::link_to,
    writing::translated_texts::{Texts, number, text, text_with, texts},
};

const TEMPLATE: &str = "pages/dashboard/economy/_archipelago_balance.html";

/// The most given or taken at once: `ARCHIPELAGO_GRANT_MAX` of `packages/shared`.
pub(super) const MOST: i64 = 10_000;

#[derive(Default, Deserialize)]
pub struct Asked {
    #[serde(default)]
    member: String,
}

/// What the bot answers.
#[derive(Deserialize)]
struct Purse {
    doubloons: i64,
}

#[derive(Default, Serialize)]
struct Balance {
    label: String,
    is_empty: bool,
    has_failed: bool,
}

#[derive(Serialize)]
struct BalancePart {
    balance: Balance,
    text: Texts,
}

/// `None` for what can't be the id of a member: it goes in an address.
fn path_of(member: &str) -> Option<String> {
    let is_id = !member.is_empty() && member.bytes().all(|byte| byte.is_ascii_digit());
    is_id.then(|| format!("{PATH}/purses/{member}"))
}

/// `GET /archipelago/purse?member={id}`
pub async fn show_balance(
    visit: Visit,
    asked: Result<Query<Asked>, QueryRejection>,
    request: Page,
) -> Response {
    let Query(asked) = asked.unwrap_or_default();
    let purse = match path_of(&asked.member) {
        Some(path) => visit.ask_bot::<Purse>(&path).await,
        None => None,
    };
    shown(request, purse.as_ref())
}

/// `POST /archipelago/purse`: `way` is `give` or `take`.
pub async fn change_balance(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_token(&request)?;
    let amount = sent_field(&request, "amount").parse::<i64>().unwrap_or(0);
    let amount = if sent_field(&request, "way") == "take" {
        -amount
    } else {
        amount
    };
    let Some(path) = path_of(sent_field(&request, "member")) else {
        return Ok(refuse(&visit, &request, "api_err_arc_bad_member").await);
    };
    let sent = visit
        .send_to_bot(Method::POST, &path, &json!({ "amount": amount }))
        .await;
    let back = link_to(visit.guild_id(), PATH);
    let answer = match sent {
        Ok(answer) => answer,
        Err(refusal) => return Ok(say_why(&request, refusal, &back).await),
    };
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text("arcp_purse_done"));
        return Ok(Redirect::to(&back).into_response());
    }
    let purse = answer["doubloons"]
        .as_i64()
        .map(|doubloons| Purse { doubloons });
    Ok(saved_form(shown(request, purse.as_ref())))
}

async fn refuse(visit: &Visit, request: &Page, why: &str) -> Response {
    let failure = Failure::refused(StatusCode::BAD_REQUEST, &text(why));
    refused(request, failure, &link_to(visit.guild_id(), PATH)).await
}

async fn say_why(request: &Page, refusal: Refusal, back: &str) -> Response {
    refused(request, from_bot(refusal), back).await
}

fn shown(request: Page, purse: Option<&Purse>) -> Response {
    let balance = match purse {
        Some(Purse { doubloons }) => Balance {
            label: text_with("arcp_purse_balance", &[("count", &number(*doubloons))]),
            is_empty: *doubloons == 0,
            has_failed: false,
        },
        None => Balance {
            has_failed: true,
            ..Balance::default()
        },
    };
    let part = BalancePart {
        balance,
        text: texts(TEXTS),
    };
    render_page(request, TEMPLATE, None, MODULE, &part)
}
