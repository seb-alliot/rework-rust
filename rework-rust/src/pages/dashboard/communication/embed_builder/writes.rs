//! Sending the message, which `guild::embed_builder` writes in Discord.
use runique::{http::request::Request as Page, prelude::*, success};

use super::{MESSAGE_ID, PATH};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit, render_page};
use forms_embed_builder::BuiltMessage;
use tools::{
    forms::htmx_forms::{is_from_htmx, leaving_for, refused, telling_in_page, why_refused},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// The field that holds the message just sent: a second send changes it.
#[derive(Serialize)]
struct SentMessage {
    message_id: String,
    may_manage: bool,
    text: &'static Texts,
}

/// `POST /embed-builder/send`.
pub async fn send_message(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    let (message_id, said) = match send(&engine, &visit, &request).await {
        Ok(sent) => sent,
        Err(failure) => return Ok(refused(&request, failure, &back).await),
    };
    let said = text(said);
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(leaving_for(&request, &back));
    }
    let field = SentMessage {
        message_id,
        may_manage: true,
        text: kept_texts(&["embed_builder_msg_id_ph"]),
    };
    let field = render_page(request, MESSAGE_ID, None, "builder", &field);
    let notified = text("api_ok_send_or_update_embed");
    Ok(telling_in_page(field, &said, &[notified]))
}

/// The message sent or changed, and the text that says so.
async fn send(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<(String, &'static str), Failure> {
    let form = request.form::<BuiltMessage>(BuiltMessage::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let nothing = StrMap::default();
    let sent = request.prisme.checked_data().unwrap_or(&nothing);
    if let Some(why) = form.refusal(sent) {
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &text(why)));
    }
    let message_id = guild_embed_builder::send(engine, &visit.member, &form.body(sent)).await?;
    let said = if form.is_edit() {
        "embed_builder_edit_success"
    } else {
        "embed_builder_send_success"
    };
    Ok((message_id, said))
}
