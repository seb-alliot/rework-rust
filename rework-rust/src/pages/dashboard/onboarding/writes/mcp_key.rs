//! What the step `mcp` makes: a key, shown once. Nothing of it is kept nor logged here.
use runique::{http::request::Request as Page, prelude::*};

use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_core::access::Own;
use guild_mcp_keys::{self as mcp_keys, formulaires::NewKey};
use tools::{
    answers::route_answers::{path_with, read_long_answer, read_long_answer_or_say},
    forms::htmx_forms::{accepted, with_failure_message},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/_mcp_key.html";

const TEXTS: &[&str] = &[
    "onb_mcp_copied",
    "onb_mcp_copy",
    "onb_mcp_example_1",
    "onb_mcp_example_2",
    "onb_mcp_example_3",
    "onb_mcp_key_ready",
    "onb_mcp_key_warning",
    "onb_mcp_try",
    "onb_mcp_url_label",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Made {
    id: String,
    full_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DirectLink {
    direct_url: String,
}

#[derive(Serialize)]
struct ShownKey {
    secret: String,
    /// `None` when it couldn't be made: the key works without.
    direct_url: Option<String>,
    text: &'static Texts,
}

/// `POST …/mcp-key`: answers the part that shows the key.
pub async fn make_mcp_key(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<NewKey>(&request, NewKey::NAME).await?;
    let member = Own(visit.member.clone());
    let made = mcp_keys::create(visit.engine(), member, JsonBody(form.body()));
    let made = read_long_answer_or_say::<Made>(made).await;
    let made = made.map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why))?;
    let link = mcp_keys::read_direct_link(
        visit.engine(),
        visit.member.clone(),
        path_with("key_id", &made.id)?,
        request.headers.clone(),
    );
    let link = read_long_answer::<DirectLink>(link).await;
    let key = ShownKey {
        secret: made.full_key,
        direct_url: link.map(|link| link.direct_url),
        text: kept_texts(TEXTS),
    };
    let part = render_page(request, TEMPLATE, None, "key", &key);
    Ok(with_failure_message(part, &text("api_ok_create_mcp_key")))
}
