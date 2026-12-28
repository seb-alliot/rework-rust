//! `POST /form/{form_id}/submit`: the answers, which the bot keeps and tells the staff of.
use runique::{
    axum::http::{Method, request::Parts},
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{InPath, of_theme, read, texts::TEXTS};
use base_bot::relay::send_to_bot;
use base_web::response::Failure;
use dashboard_frame::{economy::page_writes::sent_form_values, visit::member_visit::render_page};
use forms_user::FormAnswers;
use tools::{
    answers::refusal_texts::refused_by_bot,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/public_form/_sent.html";

#[derive(Serialize)]
struct Sent {
    confirmation: String,
    text: &'static Texts,
}

/// The page takes the thanks in place of the form.
pub async fn submit(
    Extension(engine): Extension<AEngine>,
    Path(InPath { form_id }): Path<InPath>,
    parts: Parts,
    request: Page,
) -> Result<Response, Failure> {
    let missing = || Failure::refused(StatusCode::NOT_FOUND, &text("pfm_not_found"));
    let form = read(engine, &form_id).await.ok_or_else(missing)?;
    let mut sent = sent_form_values::<FormAnswers>(&request).await?;
    let answers = sent["answers"].take();
    let kind = if form.form_type.as_deref() == Some("custom") {
        "custom-forms"
    } else {
        "forms"
    };
    let path = format!("/api/public/{kind}/{form_id}/submit");
    let body = json!({
        // The questions with these ids are also told apart from the answers.
        "discordId": written(&answers, "discord_id"),
        "email": written(&answers, "email"),
        "username": written(&answers, "discord_username"),
        "data": answers,
    });
    send_to_bot(&parts, Method::POST, &path, &body)
        .await
        .map_err(refused_by_bot)?;
    let confirmation = of_theme(&form.theme, "confirmationText");
    let shown = Sent {
        confirmation: confirmation.unwrap_or_else(|| text("pfm_sent_desc")),
        text: kept_texts(TEXTS),
    };
    Ok(render_page(request, TEMPLATE, None, "sent", &shown))
}

fn written<'a>(answers: &'a Value, id: &str) -> Option<&'a str> {
    answers[id].as_str().filter(|answer| !answer.is_empty())
}
