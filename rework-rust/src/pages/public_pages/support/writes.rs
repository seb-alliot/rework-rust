//! What a visitor sends: their request, then what they add to it. The rules of the
//! tickets (`guild::tickets::outside_discord`) hold the limits and the refusals.
use runique::{
    axum::body::Bytes,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_value, json},
        *,
    },
};

use super::{Message, SavedMessage, texts::TEXTS};
use base_web::{request::VisitorIp, response::Failure};
use dashboard_frame::{economy::page_writes::answer_of_write, visit::member_visit::render_page};
use guild_tickets::{
    formulaires::{AskerReply, WebTicket},
    outside_discord,
};
use tools::{
    answers::route_answers::path_of,
    forms::htmx_forms::{accepted, sent_field},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text_with},
    },
};

const CREATED: &str = "pages/support/_created.html";
const MESSAGE: &str = "pages/support/_message.html";

/// What a visitor keeps of the request they sent.
#[derive(Serialize)]
struct Created {
    title: String,
    /// Where they follow it.
    address: String,
    has_email: bool,
    text: &'static Texts,
}

/// `POST /support/{guild_id}/submit`: the page takes the link of the ticket in place of
/// the form.
pub async fn submit(
    engine: Extension<AEngine>,
    visitor: VisitorIp,
    request: Page,
) -> Result<Response, Failure> {
    accepted::<WebTicket>(&request, WebTicket::NAME).await?;
    let sent = |name| sent_field(&request, name).trim();
    let asked = json!({
        "name": sent("name"),
        "email": sent("email"),
        "discordId": sent("discordId"),
        "ticketTypeId": sent("ticketTypeId"),
        "subject": sent("subject"),
        "description": sent("description"),
    });
    let path = path_of(json!({ "guild_id": request.get_path("guild_id") }))?;
    let opened = outside_discord::open(engine, visitor, path, body_of(&asked));
    let ticket = answer_of_write(opened).await?;
    let said = |name: &str| ticket[name].as_str().unwrap_or_default();
    let id = said("ticketId");
    let short = &id[id.len().saturating_sub(6)..];
    let created = Created {
        title: text_with("pub_ticket_created", &[("id", short)]),
        address: format!("/support/track/{}", said("trackingToken")),
        has_email: !sent("email").is_empty(),
        text: kept_texts(TEXTS),
    };
    Ok(render_page(request, CREATED, None, "created", &created))
}

/// `POST /support/track/{token}/reply`: the page puts the message after the others.
pub async fn reply(
    engine: Extension<AEngine>,
    visitor: VisitorIp,
    request: Page,
) -> Result<Response, Failure> {
    accepted::<AskerReply>(&request, AskerReply::NAME).await?;
    let said = json!({ "content": sent_field(&request, "content").trim() });
    let path = path_of(json!({ "token": request.get_path("token") }))?;
    let answered = outside_discord::answer(engine, visitor, path, body_of(&said));
    let mut answer = answer_of_write(answered).await?;
    let message = Message::from(from_value::<SavedMessage>(answer["message"].take())?);
    Ok(render_page(request, MESSAGE, None, "message", &message))
}

fn body_of(sent: &Value) -> Bytes {
    Bytes::from(sent.to_string())
}
