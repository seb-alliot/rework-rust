//! What the page changes: the score worked out again, and the alert on its drops.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Asked, PATH, Tab, show};
use base::common::web::{request::JsonBody, response::Failure};
use guild_analytics::{formulaires::PulseWatch, kept::alerts, pulse as scores};
use guild_core::access::Own;
use pages_core::dashboard::{
    communication::answers::written_by,
    shared::{
        forms::htmx_forms::{
            check_action, is_from_htmx, refused, why_refused, with_failure_message,
        },
        page::{member_visit::Visit, opened_page::OpenedPage},
        writing::translated_texts::{text, text_with},
    },
};

/// `POST /pulse/recompute`
pub async fn recompute(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => written_by(scores::refresh(visit.engine(), visit.member.clone())).await,
        Err(failure) => Err(failure),
    };
    let written = written.map(|answer| {
        let days = answer["recomputedDays"].as_u64().unwrap_or_default();
        text_with("pulse_recomputed", &[("days", &days.to_string())])
    });
    answer(&engine, &visit, request, written).await
}

/// `POST /pulse/watch`
pub async fn watch(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<PulseWatch>(PulseWatch::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let mut rule = json!({
                "name": text("pulse_watch_rule_name"),
                "metric": "pulseScore",
                "condition": "drop_pct",
                "window": "day",
                "channelId": null,
                "enabled": true,
                "cooldownHours": 24,
            });
            if let Some(rule) = rule.as_object_mut() {
                rule.extend(form.into_form().sent());
            }
            let member = Own(visit.member.clone());
            written_by(alerts::add(visit.engine(), member, JsonBody(rule))).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| text("pulse_watch_created"));
    answer(&engine, &visit, request, written).await
}

/// The tab it was asked from once written, which says it; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<String, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let said = match written {
        Ok(said) => said,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let tab = match opened.tab.as_str() {
        "sante" => Tab::Sante,
        "predictions" => Tab::Predictions,
        _ => Tab::Apercu,
    };
    let page = show(engine, visit, request, tab, &opened.asked::<Asked>()).await?;
    Ok(with_failure_message(page, &said))
}
