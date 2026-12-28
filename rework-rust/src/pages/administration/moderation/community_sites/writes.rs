//! What `/admin/sites` changes. The refusals come as the codes of a site.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    serde::de::IgnoredAny,
};

use super::{PATH, community_sites, reported};
use administration_frame::{
    visit::Visit,
    writes::{Written, drawn_again, same_in_address},
};
use base_web::{request::JsonBody, response::Failure};
use form_shared::settings_parts::field_text;
use forms_administration::{HiddenTemplate, ReportDecision, SuspendedSite};
use page_site::reasons::refusal_text;
use tools::{
    answers::{refusal_texts::refused_saying, route_answers::read_answer_or_why},
    forms::htmx_forms::{accepted, check_action},
    writing::translated_texts::text,
};

/// `POST /admin/sites/reports/{report_id}`: settled, dismissed or opened again.
pub async fn decide_report(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<ReportDecision>(&request, ReportDecision::NAME).await?;
        let body = json!({ "status": field_text(form.forms(), "status") });
        let report = same_in_address(&request, "report_id")?;
        let (engine, member) = (visit.engine(), visit.signed_in());
        done(
            reported::decide_report(engine, member, report, JsonBody(body)),
            "",
        )
        .await
    }
    .await;
    again(visit, &request, written).await
}

/// `POST /admin/sites/templates/{template_id}`: out of the gallery, or back in it.
pub async fn hide_template(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<HiddenTemplate>(&request, HiddenTemplate::NAME).await?;
        let body = json!({ "hidden": form.cleaned::<bool>("hidden") });
        let template = same_in_address(&request, "template_id")?;
        let (engine, member) = (visit.engine(), visit.signed_in());
        done(
            reported::hide_template(engine, member, template, JsonBody(body)),
            "",
        )
        .await
    }
    .await;
    again(visit, &request, written).await
}

/// `POST /admin/sites/{site_id}/suspend`
pub async fn suspend(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<SuspendedSite>(&request, SuspendedSite::NAME).await?;
        let body = json!({ "reason": field_text(form.forms(), "suspended_reason") });
        let site = same_in_address(&request, "site_id")?;
        let (engine, member) = (visit.engine(), visit.signed_in());
        let route = reported::suspend(engine, member, site, JsonBody(body));
        done(route, "ste_admin_suspended").await
    }
    .await;
    again(visit, &request, written).await
}

/// `POST /admin/sites/{site_id}/unsuspend`
pub async fn unsuspend(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        check_action(&request).await?;
        let site = same_in_address(&request, "site_id")?;
        let route = reported::unsuspend(visit.engine(), visit.signed_in(), site);
        done(route, "ste_admin_unsuspended").await
    }
    .await;
    again(visit, &request, written).await
}

/// What `said`, the name of a text, says once `route` answered; empty for nothing.
async fn done(route: impl Future<Output = Result<Response, Failure>>, said: &str) -> Written {
    let answer = read_answer_or_why::<IgnoredAny>(route).await;
    answer.map_err(|refusal| refused_saying(refusal, refusal_text))?;
    Ok(if said.is_empty() {
        String::new()
    } else {
        text(said)
    })
}

async fn again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| community_sites(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}
