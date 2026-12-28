//! How the setup ends: with a code, without a payment, or put off. A payment ends it too:
//! the bot does it once Stripe tells it.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::told;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::Visit;
use forms_server_settings::SetupCode;
use guild_onboarding as saved_setup;
use tools::{
    answers::route_answers::read_answer_or_why,
    forms::htmx_forms::{accepted, check_action, leaving_for},
    page::page_links::home_of,
};

/// `POST …/activation`: the bot opens Kotbo to the server. The setup goes on: its last
/// screen, asked again, no longer offers a plan.
pub async fn activate(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<SetupCode>(&request, SetupCode::NAME).await?;
    visit
        .send_to_bot(Method::POST, "/activate", &form.body())
        .await
        .map_err(told)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST …/finish`: leaves for the dashboard, on the plan the server has.
pub async fn finish(visit: Visit, request: Page) -> Result<Response, Failure> {
    end_setup(&visit, &request, json!({})).await
}

/// `POST …/defer`: leaves for the dashboard, which offers to finish.
pub async fn finish_later(visit: Visit, request: Page) -> Result<Response, Failure> {
    end_setup(&visit, &request, json!({ "deferred": true })).await
}

async fn end_setup(visit: &Visit, request: &Page, how: Value) -> Result<Response, Failure> {
    check_action(request).await?;
    let ended = saved_setup::complete(visit.engine(), visit.member.clone(), JsonBody(how));
    let ended = read_answer_or_why::<Value>(ended).await;
    ended.map_err(told)?;
    Ok(leaving_for(request, &home_of(visit.guild_id())))
}
