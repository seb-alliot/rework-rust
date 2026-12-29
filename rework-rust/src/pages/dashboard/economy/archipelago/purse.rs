//! The doubloons of a member: `components/archipelago/purse.html`.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    success,
};

use super::{MODULE, PATH, page_texts::TEXTS};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::done_by,
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use guild_core::access::Own;
use guild_economy::archipelago::purses;
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::{check_token, is_from_htmx, refused, saved_form, sent_field},
    page::page_links::link_to,
    writing::translated_texts::{Texts, number, text, text_with, texts},
};

const TEMPLATE: &str = "pages/dashboard/economy/_archipelago_balance.html";

/// The most given or taken at once.
pub(super) const MOST: i64 = purses::MOST as i64;

#[derive(Default, Deserialize)]
pub struct Asked {
    #[serde(default)]
    member: String,
}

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

/// `GET /archipelago/purse?member={id}`
pub async fn show_balance(
    visit: Visit,
    asked: Result<Query<Asked>, QueryRejection>,
    request: Page,
) -> Response {
    let Query(asked) = asked.unwrap_or_default();
    let purse = match path_with("user_id", &asked.member) {
        Ok(sailor) => read_answer(purses::read(visit.engine(), visit.member.clone(), sailor)).await,
        Err(_) => None,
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
    let sailor = path_with("user_id", sent_field(&request, "member"))?;
    let member = Own(visit.member.clone());
    let body = JsonBody(json!({ "amount": amount }));
    let changed = done_by(purses::change(visit.engine(), member, sailor, body)).await;
    let back = link_to(visit.guild_id(), PATH);
    let answer = match changed {
        Ok(answer) => answer,
        Err(failure) => return Ok(refused(&request, failure, &back).await),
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
