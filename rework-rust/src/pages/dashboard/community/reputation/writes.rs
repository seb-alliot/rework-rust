//! What the page changes. The rules are in `guild_reputation`.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::IgnoredAny,
};

use super::{PATH, show, tiers};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::{done_by, refused_by},
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        opened_page::OpenedPage,
    },
};
use form_shared::page_form::PageForm;
use guild_core::access::Own;
use guild_reputation::{
    formulaires::{MemberReset, PointsAdjustment, ReputationSettings, TierEditor},
    settings, staff_changes,
};
use tools::{
    answers::route_answers::{path_with, read_answer_or_why},
    forms::htmx_forms::{check_action, is_from_htmx, refused, why_refused, with_failure_message},
    people::role_tiers::NewLine,
    writing::translated_texts::text,
};

const TIER_LINE: &str = "pages/dashboard/community/_role_tier_line.html";

/// `POST /reputation/rules`: who thanks whom, how often and what it gives.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<ReputationSettings>(ReputationSettings::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let nothing = StrMap::new();
            let sent = request.prisme.checked_data().unwrap_or(&nothing);
            change(&visit, Value::Object(form.into_form().body(sent))).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    Box::pin(answer(&engine, &visit, request, written, SAVED)).await
}

/// `POST /reputation/roles`: the roles the points bring.
pub async fn save_tiers(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<TierEditor>(TierEditor::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => change(&visit, form.into_form().body()).await,
        Err(form) => Err(why_refused(form.forms())),
    };
    Box::pin(answer(&engine, &visit, request, written, SAVED)).await
}

/// `GET /reputation/roles/new`: one more tier, after those in the form.
pub async fn new_tier(Query(written): Query<StrMap>, _visit: OwnVisit, request: Page) -> Response {
    match NewLine::after(&written, tiers::STEP, tiers::TEXTS) {
        Some(line) => render_page(request, TIER_LINE, None, "added", &line),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

/// `POST /reputation/adjustments`: points given to a member, or taken.
pub async fn adjust_points(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<PointsAdjustment>(PointsAdjustment::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let body = form.body_for(form.member());
            let member = visit.member.clone();
            let given = staff_changes::adjust(visit.engine(), member, JsonBody(body));
            done_by(given).await.map(drop)
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(
        &engine,
        &visit,
        request,
        written,
        "api_ok_adjust_reputation",
    )
    .await
}

/// `POST /reputation/reset/member`: the points of one member.
pub async fn reset_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<MemberReset>(MemberReset::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let body = json!({ "scope": "member", "userId": form.member() });
            reset(&visit, body).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    Box::pin(answer(
        &engine,
        &visit,
        request,
        written,
        "api_ok_reset_reputation",
    ))
    .await
}

/// `POST /reputation/reset/everyone`
pub async fn reset_everyone(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = json!({ "scope": "guild" });
    let written = reset(&visit, body).await;
    Box::pin(answer(
        &engine,
        &visit,
        request,
        written,
        "api_ok_reset_reputation",
    ))
    .await
}

/// `POST /reputation/votes/{vote_id}/remove`
pub async fn remove_vote(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let vote = path_with("vote_id", request.get_path("vote_id").unwrap_or_default())?;
    let removed = staff_changes::remove_vote(visit.engine(), visit.member.clone(), vote);
    let written = done_by(removed).await.map(drop);
    answer(
        &engine,
        &visit,
        request,
        written,
        "api_ok_delete_reputation_vote",
    )
    .await
}

const SAVED: &str = "api_ok_update_reputation_config";

/// `PATCH /reputation/config`, whose route holds the rights and the limits.
async fn change(visit: &Visit, sent: Value) -> Result<(), Failure> {
    read_answer_or_why::<IgnoredAny>(settings::change(
        visit.engine(),
        Own(visit.member.clone()),
        JsonBody(sent),
    ))
    .await
    .map(drop)
    .map_err(refused_by)
}

/// `POST /reputation/reset`.
async fn reset(visit: &Visit, sent: Value) -> Result<(), Failure> {
    let member = visit.member.clone();
    let reset = staff_changes::reset(visit.engine(), member, JsonBody(sent));
    done_by(reset).await.map(drop)
}

/// The tab the form was sent from, which says `said`; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<(), Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let said = text(said);
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let page = show(engine, visit, request, &opened.tab, opened.asked()).await?;
    Ok(with_failure_message(page, &said))
}
