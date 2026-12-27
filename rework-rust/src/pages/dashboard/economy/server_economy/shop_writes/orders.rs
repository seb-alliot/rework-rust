//! The orders of the shop: the bot decides on them, and delivers them on Discord.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use crate::{
    shop::explained,
    writes::{Then, answer},
};
use base_web::response::Failure;
use dashboard_frame::{
    economy::page_writes::{Said, sent_form_values},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_economy::formulaires::OrderRefusal;
use tools::{answers::refusal_texts, forms::htmx_forms::check_action};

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
    let order = request.get_path("order_id").unwrap_or_default();
    let path = format!(
        "/api/shop-admin/{}/orders/{}/decide",
        visit.guild_id(),
        urlencoding::encode(order)
    );
    let body = json!({ "approve": approves, "reason": reason });
    let decided = visit.send_to_bot_at(Method::POST, &path, &body).await;
    decided.map(drop).map_err(|refusal| {
        refusal_texts::refused_saying(refusal, |refusal| {
            explained(&refusal_texts::refusal_text(refusal))
        })
    })
}
