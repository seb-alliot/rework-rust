//! The settings, and the seasons planned.
use chrono_tz::Tz;
use runique::{
    axum::{body::Body, extract::rejection::PathRejection, http},
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{bad_request, show_page_again, told};
use crate::{InPath, MODULE, PART, Tab, tab_in};
use base_bot::relay::Refusal;
use base_web::response::Failure;
use base_writing::format::iso_date;
use dashboard_frame::visit::member_visit::Visit;
use guild_clans::{
    formulaires::{ClansPart, ClansSettings, SeasonPlan},
    settings,
};
use guild_core::{access::Own, modules::switch};
use page_seasons::instant;
use tools::{
    answers::route_answers::read_answer_or_why,
    forms::htmx_forms::{check_action, refused, why_refused},
    writing::translated_texts::text,
};

const SETTINGS_SAVED: &str = "clan_success_settings_saved";

/// `POST /clans` and `POST /clans/{tab}`: the settings of the tab.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_in(in_path);
    let here = tab.address(visit.guild_id());
    let part = match tab {
        Tab::Clans => ClansPart::Sharing,
        Tab::Points => ClansPart::Gains,
        Tab::Bets => ClansPart::Bets,
        Tab::Seasons => return plan_season(&engine, &visit, request, &here).await,
        Tab::Admin => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let mut form = request.form::<ClansSettings>(ClansSettings::NAME);
    form.keep_part(part);
    let saved = settings::save_sent(&engine, &visit.member, form, &request);
    // What was typed stays in the page when it is refused.
    if let Err(refusal) = read_answer_or_why::<Value>(saved).await {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    show_page_again(
        &engine,
        &visit,
        request,
        tab,
        PART,
        Some(text(SETTINGS_SAVED)),
    )
    .await
}

/// `PATCH /clans`: only what is sent changes.
pub async fn change_settings(visit: &Visit, sent: Map<String, Value>) -> Result<(), Refusal> {
    read_answer_or_why::<Value>(async {
        let mut request = http::Request::new(Body::from(Value::Object(sent).to_string()));
        *request.method_mut() = Method::PATCH;
        let json = HeaderValue::from_static("application/json");
        request
            .headers_mut()
            .insert(http::header::CONTENT_TYPE, json);
        Box::pin(settings::save_settings(
            visit.engine(),
            Own(visit.member.clone()),
            request,
        ))
        .await
    })
    .await
    .map(|_| ())
}

/// Both dates, on the clock of the member; on that of the server without script.
fn plan_season(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    here: &str,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let form = request.form::<SeasonPlan>(SeasonPlan::NAME);
        let plan = match ValidationForm::try_form(form, &request).await {
            Ok(form) => form.into_form(),
            Err(form) => return Ok(refused(&request, why_refused(form.forms()), here).await),
        };
        let (Some(starts), Some(ends)) = (plan.starts_at(), plan.ends_at()) else {
            let failure = bad_request("clan_err_invalid_dates");
            return Ok(refused(&request, failure, here).await);
        };
        let zone = match plan.zone().parse::<Tz>() {
            Ok(zone) => zone,
            Err(_) => visit.timezone(engine).await?,
        };
        let (starts, ends) = (instant(starts, &zone), instant(ends, &zone));
        if starts >= ends {
            let failure = bad_request("clan_err_end_before_start");
            return Ok(refused(&request, failure, here).await);
        }
        let dates = Map::from_iter([
            (
                "clanSeasonStartsAt".to_string(),
                json!(iso_date(&starts.naive_utc())),
            ),
            (
                "clanSeasonEndsAt".to_string(),
                json!(iso_date(&ends.naive_utc())),
            ),
        ]);
        change_planning(engine, visit, request, dates, "clan_success_planning_saved").await
    })
}

/// `POST /clans/seasons/forget`: no season follows by itself any more.
pub async fn forget_planning(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let dates = Map::from_iter([
        ("clanSeasonStartsAt".to_string(), Value::Null),
        ("clanSeasonEndsAt".to_string(), Value::Null),
    ]);
    let said = "clan_success_planning_reset";
    change_planning(&engine, &visit, request, dates, said).await
}

async fn change_planning(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    dates: Map<String, Value>,
    said: &str,
) -> Result<Response, Failure> {
    if let Err(refusal) = change_settings(visit, dates).await {
        let here = Tab::Seasons.address(visit.guild_id());
        return Ok(refused(&request, told(refusal), &here).await);
    }
    show_page_again(engine, visit, request, Tab::Seasons, PART, Some(text(said))).await
}

/// `POST /clans/module/resume`: a full reset stopped the clans, while the module
/// itself stays on.
pub async fn resume(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    // The button is over every tab: the address says which one.
    let tab = Tab::named(request.get_query("tab"));
    let path = format!("/modules/{MODULE}");
    let body = json!({ "status": "active" });
    let answer = match visit.send_to_bot(Method::PUT, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            let here = tab.address(visit.guild_id());
            return Ok(refused(&request, told(refusal), &here).await);
        }
    };
    switch::record_answer(&engine, &visit.member, answer).await?;
    show_page_again(&engine, &visit, request, tab, PART, None).await
}
