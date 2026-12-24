//! The messages tried, and sent again.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{show_failure, show_page_again};
use crate::Asked;
use base::common::web::response::Failure;
use guild_outgoing_webhooks as hooks;
use pages_core::dashboard::shared::{
    answers::{
        refusal_texts,
        route_answers::{path_of, path_with, read_answer_or_why, read_long_answer_or_say},
    },
    forms::htmx_forms::check_action,
    page::member_visit::Visit,
    writing::translated_texts::text_with,
};

/// Where the window of the form says why it is refused, and where the form goes by
/// itself.
pub(super) const REFUSAL: &str = "pages/dashboard/integrations/_webhook_refusal.html";

/// `POST /webhooks/{webhook_id}/test`: sends the test event.
pub async fn test(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked::by(&request);
    let id = asked.id.as_deref().unwrap_or_default();
    let sent = read_long_answer_or_say::<Value>(async {
        let hook = path_with("webhook_id", id)?;
        hooks::test(visit.engine(), visit.member.clone(), hook).await
    })
    .await;
    tell_attempt(&engine, &visit, request, asked, sent).await
}

/// `POST /webhooks/{webhook_id}/deliveries/{delivery_id}/redeliver`.
pub async fn send_again(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked {
        delivery: request.get_path("delivery_id").map(str::to_string),
        ..Asked::by(&request)
    };
    let named = json!({
        "webhook_id": asked.id,
        "delivery_id": asked.delivery,
    });
    let sent = read_long_answer_or_say::<Value>(async {
        hooks::send_again(visit.engine(), visit.member.clone(), path_of(named)?).await
    })
    .await;
    tell_attempt(&engine, &visit, request, asked, sent).await
}

/// Says what became of what was sent, over the log that now holds it.
async fn tell_attempt(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
    sent: Result<Value, String>,
) -> Result<Response, Failure> {
    let result = match sent {
        Ok(mut sent) => sent["result"].take(),
        Err(why) => {
            let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
            return show_failure(visit, &request, failure, &asked).await;
        }
    };
    let is_received = result["ok"] == true;
    let code = result["responseStatus"].as_i64();
    let said = match code {
        _ if is_received => text_with(
            "owh_attempt_ok",
            &[
                ("status", &code.unwrap_or(0).to_string()),
                ("ms", &result["durationMs"].to_string()),
            ],
        ),
        Some(code) => text_with("owh_attempt_http_error", &[("status", &code.to_string())]),
        None => {
            let why = result["responseBody"].as_str().unwrap_or_default();
            text_with("owh_attempt_network_error", &[("reason", why)])
        }
    };
    show_page_again(engine, visit, request, &asked, (is_received, said)).await
}

pub(super) async fn read(
    answer: impl Future<Output = Result<Response, Failure>>,
) -> Result<Value, Failure> {
    let answer = read_answer_or_why::<Value>(answer).await;
    answer
        .map_err(|refusal| Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal)))
}
