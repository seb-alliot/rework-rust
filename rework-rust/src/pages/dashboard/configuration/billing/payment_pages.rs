//! What the buttons open: the pages of Stripe where a plan is paid or changed.
//! The bot, which talks to Stripe, makes their address.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::PATH;
use base::{bot::relay::Refusal, common::web::response::Failure};
use formulaires::billing::{PlanCheckout, SubscriptionTransfer};
use pages_core::dashboard::shared::{
    answers::refusal_texts,
    forms::htmx_forms::{check_action, leaving_for, refused, why_refused, with_failure_message},
    page::{member_visit::OwnVisit, page_links::link_to},
    writing::translated_texts::text,
};

/// `POST /billing`: pays for a plan.
pub async fn buy_plan(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let sent = request.form::<PlanCheckout>(PlanCheckout::NAME);
    let answer = match ValidationForm::try_form(sent, &request).await {
        Ok(plan) => {
            let answer = visit
                .send_to_bot(Method::POST, "/billing/checkout", &plan.body())
                .await;
            address_in(answer, "bill_err_checkout")
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    open_payment_page(&request, answer, visit.guild_id()).await
}

/// `POST /billing/portal`: the subscription of the server.
pub async fn open_portal(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let answer = visit
        .send_to_bot(Method::POST, "/billing/portal", &json!({}))
        .await;
    let address = address_in(answer, "bill_err_portal");
    open_payment_page(&request, address, visit.guild_id()).await
}

/// `POST /billing/owned/{server_id}/portal`: the subscription the member pays on
/// another server, perhaps one they left. The bot checks it is theirs.
pub async fn open_owned_portal(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let server = urlencoding::encode(request.get_path("server_id").unwrap_or_default());
    let path = format!("/api/dashboard/billing/owned/{server}/portal");
    let answer = visit.send_to_bot_at(Method::POST, &path, &json!({})).await;
    let address = address_in(answer, "bill_err_portal");
    open_payment_page(&request, address, visit.guild_id()).await
}

/// `POST /billing/transfer`: the subscription goes to another server, whose page
/// is then opened.
pub async fn transfer(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let sent = request.form::<SubscriptionTransfer>(SubscriptionTransfer::NAME);
    let target = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.target(),
        Err(_) => None,
    };
    let answer = match &target {
        Some(target) => visit
            .send_to_bot(
                Method::POST,
                "/billing/transfer",
                &json!({ "targetGuildId": target }),
            )
            .await
            .map(|_| link_to(target, PATH))
            .map_err(refusal_message),
        None => Err(Failure::refused(
            StatusCode::BAD_REQUEST,
            &text("bill_transfer_err"),
        )),
    };
    let is_done = answer.is_ok();
    let response = open_payment_page(&request, answer, visit.guild_id()).await?;
    Ok(if is_done {
        with_failure_message(response, &text("bill_transfer_done"))
    } else {
        response
    })
}

/// The address Stripe's page is at, or why there is none; `failure` when the bot
/// doesn't say.
fn address_in(answer: Result<Value, Refusal>, failure: &str) -> Result<String, Failure> {
    let answer = answer.map_err(refusal_message)?;
    let address = answer["url"].as_str().filter(|url| !url.is_empty());
    address
        .map(str::to_string)
        .ok_or_else(|| Failure::refused(StatusCode::BAD_GATEWAY, &text(failure)))
}

fn refusal_message(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
}

async fn open_payment_page(
    request: &Page,
    answer: Result<String, Failure>,
    guild_id: &str,
) -> Result<Response, Failure> {
    Ok(match answer {
        Ok(address) => leaving_for(request, &address),
        Err(failure) => refused(request, failure, &link_to(guild_id, PATH)).await,
    })
}
