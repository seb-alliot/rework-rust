//! The orders of the shop that wait for the staff.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::changed;
use crate::writes::{Then, answer};
use base_web::{
    request::{InAddress, JsonBody},
    response::Failure,
};
use dashboard_frame::{
    economy::page_writes::{Said, sent_form_values},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_economy::{formulaires::OrderRefusal, shop::orders};
use tools::{answers::route_answers::path_with, forms::htmx_forms::check_action};

/// `POST /economy/boutique/orders/{order_id}/approve`
pub async fn approve_order(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let done = decide(&visit, &request, true, json!("")).await;
    let done = done.map(|()| Said::of("ste_shop_order_approved"));
    answer(&engine, &visit, request, done, Then::Stays).await
}

/// `POST /economy/boutique/orders/{order_id}/refuse`
pub async fn refuse_order(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done = match sent_form_values::<OrderRefusal>(&request).await {
        Ok(mut sent) => decide(&visit, &request, false, sent["reason"].take()).await,
        Err(failure) => Err(failure),
    };
    let done = done.map(|()| Said::of("ste_shop_order_refused"));
    answer(&engine, &visit, request, done, Then::Stays).await
}

async fn decide(
    visit: &Visit,
    request: &Page,
    approves: bool,
    reason: Value,
) -> Result<(), Failure> {
    let member = Own(visit.member.clone());
    let order = path_with("order_id", request.part("order_id"))?;
    let body = JsonBody(json!({ "approve": approves, "reason": reason }));
    let decided = changed(orders::decide(visit.engine(), member, order, body));
    decided.await.map(drop)
}
