//! `POST /form/{form_id}/submit`: the answers.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{InPath, of_theme, read, texts::TEXTS};
use base_auth::signed_in::SignedIn;
use base_web::{request::VisitorIp, response::Failure};
use dashboard_frame::{economy::page_writes::sent_form_values, visit::member_visit::render_page};
use forms_user::FormAnswers;
use guild_custom_forms::answered;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text},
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
    member: Result<SignedIn, Response>,
    ip: VisitorIp,
    request: Page,
) -> Result<Response, Failure> {
    let missing = || Failure::refused(StatusCode::NOT_FOUND, &text("pfm_not_found"));
    let form = read(engine.clone(), &form_id).await.ok_or_else(missing)?;
    let mut sent = sent_form_values::<FormAnswers>(&request).await?;
    let answers = sent["answers"].take();
    let body = json!({
        // The questions with these ids are also told apart from the answers.
        "discordId": written(&answers, "discord_id"),
        "email": written(&answers, "email"),
        "username": written(&answers, "discord_username"),
        "data": answers,
    });
    let visitor = member.ok().map(|SignedIn(session)| session);
    if form.form_type.as_deref() == Some("custom") {
        answered::take_custom(&engine, &form_id, &ip, visitor, &body).await?;
    } else {
        answered::take_former(&engine, &form_id, &ip, visitor, &body).await?;
    }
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
