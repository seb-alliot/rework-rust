//! What the tab of the shop changes: its settings, its offers and its codes. The bot
//! decides on the orders, which it delivers on Discord.
use chrono::NaiveDate;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    shop::explained,
    writes::{Then, answer},
};
use base::common::{
    web::{request::JsonBody, response::Failure},
    writing::format::iso_date,
};
use guild_core::access::Own;
use guild_economy::{
    formulaires::{OfferOrder, OrderRefusal, PromoCode, ShopOffer, ShopSettings},
    shop::{offer_changes, offers, promo_codes, settings},
};
use pages_core::dashboard::{
    economy::page_writes::{Said, answer_of_write, instant_in, sent_form_values},
    shared::{
        answers::{refusal_texts, route_answers::path_with},
        forms::htmx_forms::{check_action, saying_for_information},
        page::member_visit::{OwnVisit, Visit},
        writing::translated_texts::text,
    },
};

/// `POST /economy/boutique/settings`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_form_values::<ShopSettings>(&request).await {
        Ok(mut sent) => {
            // A shop that picked no colour shows the usual one, which isn't its own.
            if let Some(sent) = sent.as_object_mut() {
                let shown = sent.remove("shownColor");
                if sent.get("webShopAccentColor") == shown.as_ref() {
                    sent.remove("webShopAccentColor");
                }
            }
            let member = Own(visit.member.clone());
            changed(settings::save_settings(
                visit.engine(),
                member,
                JsonBody(sent),
            ))
            .await
        }
        Err(failure) => Err(failure),
    };
    let saved = saved.map(|_| Said::of("ste_shop_settings_saved"));
    answer(&engine, &visit, request, saved, Then::Stays).await
}

/// `POST /economy/boutique/offers/save/{offer_id}`, `new` for one more.
pub async fn save_offer(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_form_values::<ShopOffer>(&request).await {
        Ok(sent) => {
            let member = Own(visit.member.clone());
            match request.get_path("offer_id") {
                None | Some("new") => {
                    let route = offer_changes::create(visit.engine(), member, JsonBody(sent));
                    changed(route).await
                }
                Some(id) => change_offer(&visit, id, sent).await,
            }
        }
        Err(failure) => Err(failure),
    };
    let saved = saved.map(|_| Said::of("ste_shop_offer_saved"));
    answer(&engine, &visit, request, saved, Then::Closes).await
}

async fn change_offer(visit: &Visit, id: &str, sent: Value) -> Result<Value, Failure> {
    changed(offer_changes::change(
        visit.engine(),
        Own(visit.member.clone()),
        path_with("offer_id", id)?,
        JsonBody(sent),
    ))
    .await
}

/// `POST /economy/boutique/offers/{offer_id}/{deed}`: `on`, `off`, `up`, `down` or
/// `delete`.
pub async fn act_on_offer(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request.get_path("offer_id").unwrap_or_default();
    let deed = request.get_path("deed");
    // The form of these two holds the order of the page, and its own token.
    if !matches!(deed, Some("up" | "down")) {
        check_action(&request).await?;
    }
    let done = match deed {
        Some("on") => change_offer(&visit, id, json!({ "enabled": true })).await,
        Some("off") => change_offer(&visit, id, json!({ "enabled": false })).await,
        Some("up") => move_offer(&visit, &request, id, true).await,
        Some("down") => move_offer(&visit, &request, id, false).await,
        Some("delete") => {
            let member = Own(visit.member.clone());
            let offer = path_with("offer_id", id)?;
            changed(offers::remove(visit.engine(), member, offer)).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    // One with subscribers is only turned off.
    let is_kept = done
        .as_ref()
        .is_ok_and(|answer| answer["result"] == json!("disabled"));
    let done = done.map(|_| Said::default());
    let part = answer(&engine, &visit, request, done, Then::Stays).await?;
    Ok(if is_kept {
        saying_for_information(part, &text("ste_shop_offer_disabled_instead"))
    } else {
        part
    })
}

/// Swaps the offer `id` with its neighbour, in the order the page shows.
async fn move_offer(
    visit: &Visit,
    request: &Page,
    id: &str,
    goes_up: bool,
) -> Result<Value, Failure> {
    let mut sent = sent_form_values::<OfferOrder>(request).await?;
    let Some(ids) = sent["ids"].as_array_mut() else {
        return Ok(Value::Null);
    };
    let at = ids.iter().position(|shown| shown == id);
    let with = at.and_then(|at| {
        if goes_up {
            at.checked_sub(1)
        } else {
            Some(at + 1).filter(|with| *with < ids.len())
        }
    });
    let (Some(at), Some(with)) = (at, with) else {
        // Already at the end.
        return Ok(Value::Null);
    };
    ids.swap(at, with);
    let member = Own(visit.member.clone());
    changed(offers::reorder(visit.engine(), member, JsonBody(sent))).await
}

/// `POST /economy/boutique/codes/save/{code_id}`, `new` for one more.
pub async fn save_code(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let zone = visit.timezone(&engine).await?;
    let saved = match sent_form_values::<PromoCode>(&request).await {
        Ok(mut sent) => {
            // One of the two discounts, whose other one goes.
            let (mode, value) = (sent["mode"].take(), sent["value"].take());
            let worth = |of: &str| {
                if mode == of {
                    value.clone()
                } else {
                    Value::Null
                }
            };
            sent["percentOff"] = worth("percent");
            sent["amountOff"] = worth("amount");
            if let Some(sent) = sent.as_object_mut() {
                sent.remove("mode");
                sent.remove("value");
            }
            // Good until the evening of the day picked.
            let day = sent["expiresAt"].as_str().map(str::to_string);
            let end = day
                .and_then(|day| day.parse::<NaiveDate>().ok())
                .and_then(|day| day.and_hms_opt(23, 59, 59))
                .and_then(|end| instant_in(&zone, end));
            sent["expiresAt"] = json!(end.map(|end| iso_date(&end.naive_utc())));
            let member = Own(visit.member.clone());
            match request.get_path("code_id") {
                None | Some("new") => {
                    let route = promo_codes::create(visit.engine(), member, JsonBody(sent));
                    changed(route).await
                }
                Some(id) => change_code(&visit, id, sent).await,
            }
        }
        Err(failure) => Err(failure),
    };
    let saved = saved.map(|_| Said::of("ste_shop_code_saved"));
    answer(&engine, &visit, request, saved, Then::Closes).await
}

async fn change_code(visit: &Visit, id: &str, sent: Value) -> Result<Value, Failure> {
    changed(promo_codes::change(
        visit.engine(),
        Own(visit.member.clone()),
        path_with("code_id", id)?,
        JsonBody(sent),
    ))
    .await
}

/// `POST /economy/boutique/codes/{code_id}/{deed}`: `on`, `off` or `delete`.
pub async fn act_on_code(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("code_id").unwrap_or_default();
    let done = match request.get_path("deed") {
        Some("on") => change_code(&visit, id, json!({ "enabled": true })).await,
        Some("off") => change_code(&visit, id, json!({ "enabled": false })).await,
        Some("delete") => {
            let member = Own(visit.member.clone());
            let code = path_with("code_id", id)?;
            changed(promo_codes::remove(visit.engine(), member, code)).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let done = done.map(|_| Said::default());
    answer(&engine, &visit, request, done, Then::Stays).await
}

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
        Ok(sent) => decide(&visit, &request, false, sent["reason"].clone()).await,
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
        let status = refusal.status;
        Failure::refused(status, &explained(&refusal_texts::refusal_text(refusal)))
    })
}

/// `written`, whose refusals are the codes of the shop.
async fn changed(route: impl Future<Output = impl IntoResponse>) -> Result<Value, Failure> {
    answer_of_write(route)
        .await
        .map_err(|failure| match failure {
            Failure::Refused(status, said) => {
                let code = said["error"].as_str().unwrap_or_default();
                Failure::refused(status, &explained(code))
            }
            other => other,
        })
}
