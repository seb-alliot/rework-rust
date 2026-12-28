//! The codes `/admin/activation` makes and takes away.
use runique::{
    axum::{
        body::Body,
        extract::Request,
        http::{HeaderValue, header},
    },
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, PERMANENT, activation, codes::length};
use administration_frame::{
    visit::Visit,
    writes::{Written, answer_of_route, done_by_bot, drawn_again, part_of_address, texts_of},
};
use administration_servers::activation_codes;
use base_web::response::Failure;
use forms_administration::ActivationCode;
use tools::{
    forms::htmx_forms::{accepted, sent_field},
    writing::translated_texts::{text, text_with},
};

const LENGTH: &str = "durationMinutes";

/// `POST /admin/activation/codes`
pub async fn add(visit: Visit, request: Page) -> Response {
    let written = added(&visit, &request).await;
    drawn_again(visit, &request, PATH, written, activation).await
}

/// `POST /admin/activation/codes/{code_id}/remove`
pub async fn remove(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let code = part_of_address(&request, "code_id");
        let path = format!("/api/admin/activation-codes/{code}");
        done_by_bot(&visit, &request, Method::DELETE, &path, &json!({})).await?;
        Ok(text("aact_code_deleted"))
    }
    .await;
    drawn_again(visit, &request, PATH, written, activation).await
}

/// Says the code made, and how long it opens Kotbo.
async fn added(visit: &Visit, request: &Page) -> Written {
    let is_limited = sent_field(request, "accessType") != PERMANENT;
    if is_limited && sent_field(request, LENGTH).is_empty() {
        let why = text("aact_duration_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let form = accepted::<ActivationCode>(request, ActivationCode::NAME).await?;
    let body = Value::Object(texts_of(form.forms(), &["accessType", LENGTH, "label"]));
    // The route also takes no body at all: it reads the request itself.
    let mut sent = Request::new(Body::from(body.to_string()));
    let json = HeaderValue::from_static("application/json");
    sent.headers_mut().insert(header::CONTENT_TYPE, json);
    let route = activation_codes::add(visit.engine(), visit.admin(), sent);
    let made = answer_of_route(route).await?;
    let code = made.get("code").and_then(Value::as_str).unwrap_or_default();
    let minutes = made.get(LENGTH).and_then(Value::as_i64);
    Ok(match minutes {
        Some(minutes) => text_with(
            "aact_code_generated_duration",
            &[("duration", &length(minutes)), ("code", code)],
        ),
        None => text_with("aact_code_generated", &[("code", code)]),
    })
}
