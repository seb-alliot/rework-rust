//! What the page changes. The rules are in `guild_economy::marketplace`.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{Asked, PATH, show};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::done_by,
    economy::page_writes::sent_form_values,
    visit::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
};
use guild_core::access::Own;
use guild_economy::{
    formulaires::MarketRules,
    marketplace::{settings, withdrawal},
};
use tools::{
    answers::route_answers::path_of,
    forms::htmx_forms::{
        check_action, is_from_htmx, refused, saying_failed, sent_field, with_failure_message,
    },
    writing::translated_texts::text,
};

/// `POST /marketplace/listings/{listing_id}/withdraw`: the listings are read again even
/// when it is refused, one may have been sold meanwhile.
pub async fn withdraw(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let listing = request.get_path("listing_id").unwrap_or_default();
    let named = path_of(json!({ "listing_id": listing }))?;
    let sent = JsonBody(json!({ "reason": sent_field(&request, "reason") }));
    let member = Own(visit.member.clone());
    let withdrawn = done_by(withdrawal::withdraw(visit.engine(), member, named, sent)).await;
    let opened = OpenedPage::of(&visit, &request, PATH);
    match withdrawn {
        Ok(_) => answer(&engine, &visit, request, &opened, "mar_withdrawn").await,
        Err(Failure::Refused(_, said)) if is_from_htmx(&request.headers) => {
            let page = again(&engine, &visit, request, &opened).await?;
            let why = said["error"].as_str().unwrap_or_default();
            Ok(saying_failed(page, why))
        }
        Err(failure) => Ok(refused(&request, failure, &opened.address()).await),
    }
}

/// `POST /marketplace/rules`
pub async fn save_rules(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = match sent_form_values::<MarketRules>(&request).await {
        Ok(sent) => save(&visit, sent).await,
        Err(failure) => Err(failure),
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    match saved {
        Ok(()) => answer(&engine, &visit, request, &opened, "mar_settings_saved").await,
        Err(failure) => Ok(refused(&request, failure, &opened.address()).await),
    }
}

/// Only what changes is sent: the rest would undo what is changed elsewhere meanwhile.
async fn save(visit: &Visit, sent: Value) -> Result<(), Failure> {
    let read = settings::read(visit.engine(), visit.member.clone());
    let saved = done_by(read).await?;
    let changed = changed_rules(sent, &saved["config"]);
    if changed.is_empty() {
        return Ok(());
    }
    let member = Own(visit.member.clone());
    let sent = JsonBody(Value::Object(changed));
    done_by(settings::change(visit.engine(), member, sent))
        .await
        .map(drop)
}

fn changed_rules(sent: Value, saved: &Value) -> Map<String, Value> {
    let Value::Object(sent) = sent else {
        return Map::new();
    };
    sent.into_iter()
        .filter(|(name, value)| !is_same(value, &saved[name]))
        .collect()
}

/// The form gives the items in the order of the list, not in the one they were picked.
fn is_same(sent: &Value, saved: &Value) -> bool {
    match (sent.as_array(), saved.as_array()) {
        (Some(sent), Some(saved)) => {
            sent.len() == saved.len() && sent.iter().all(|value| saved.contains(value))
        }
        _ => sent == saved,
    }
}

async fn again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    opened: &OpenedPage,
) -> Result<Response, Failure> {
    show(
        engine,
        visit,
        request,
        &opened.tab,
        &opened.asked::<Asked>(),
    )
    .await
}

/// The tab the form was sent from, which says `said`.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    opened: &OpenedPage,
    said: &str,
) -> Result<Response, Failure> {
    let said = text(said);
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let page = again(engine, visit, request, opened).await?;
    Ok(with_failure_message(page, &said))
}
