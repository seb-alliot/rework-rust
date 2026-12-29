//! The tickets of the member: their list, and the conversation of the one opened, under
//! it.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{from_value, json},
        *,
    },
};

use super::{
    member::{Member, ZONE, answer, failed, part_of_address},
    texts::TEXTS,
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{communication::answers::written_by, visit::member_visit::render_page};
use guild_core::user::tickets;
use guild_tickets::formulaires::AskerReply;
use tools::{
    answers::route_answers::{path_with, read_answer_or_why, read_long_answer},
    forms::htmx_forms::accepted,
    writing::{
        kept_texts::kept_texts,
        local_dates::{LocalDate, Written},
        ticket_states::ticket_state,
        translated_texts::Texts,
    },
};

const LIST: &str = "pages/member_space/_tickets.html";
const TICKET: &str = "pages/member_space/_ticket.html";
const MESSAGE: &str = "pages/member_space/_ticket_message.html";

/// `GET /api/user/me/tickets`
#[derive(Default, Deserialize)]
struct Saved {
    #[serde(default)]
    tickets: Vec<SavedTicket>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedTicket {
    id: String,
    guild_name: String,
    reason: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
}

/// `GET /api/user/me/tickets/{id}`
#[derive(Deserialize)]
struct Asked {
    ticket: Conversation,
}

#[derive(Deserialize)]
struct Conversation {
    reason: Option<String>,
    #[serde(default)]
    messages: Vec<SavedMessage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedMessage {
    #[serde(default)]
    is_staff: bool,
    author_name: Option<String>,
    content: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct List {
    tickets: Vec<Ticket>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Ticket {
    id: String,
    address: String,
    reason: String,
    guild_name: String,
    opened: LocalDate,
    status: String,
}

#[derive(Serialize)]
struct Opened {
    id: String,
    /// Where a reply is sent.
    replies: String,
    reason: String,
    messages: Vec<Message>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Message {
    is_staff: bool,
    author: String,
    content: String,
    at: LocalDate,
}

impl From<SavedMessage> for Message {
    fn from(saved: SavedMessage) -> Self {
        Self {
            is_staff: saved.is_staff,
            author: saved.author_name.unwrap_or_default(),
            content: saved.content.unwrap_or_default(),
            at: LocalDate::of(&saved.created_at, Written::Precise, &ZONE),
        }
    }
}

/// `GET /me/tickets`: those that can't be read are shown as none.
pub async fn show(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let read = tickets::read(Extension(engine), member.signed_in());
    let saved: Saved = read_long_answer(read).await.unwrap_or_default();
    let tickets = saved.tickets.into_iter().map(|ticket| Ticket {
        opened: LocalDate::of(&ticket.created_at, Written::Numbers, &ZONE),
        status: ticket_state(ticket.status),
        address: format!("/me/tickets/{}", runique::urlencoding::encode(&ticket.id)),
        id: ticket.id,
        reason: ticket.reason.unwrap_or_default(),
        guild_name: ticket.guild_name,
    });
    let list = List {
        tickets: tickets.collect(),
        text: kept_texts(TEXTS),
    };
    render_page(request, LIST, None, "shown", &list)
}

/// `GET /me/tickets/{ticket_id}`
pub async fn open(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let ticket_id = part_of_address(&request, "ticket_id");
    let opened = async {
        let ticket = path_with(
            "ticket_id",
            request.get_path("ticket_id").unwrap_or_default(),
        )?;
        tickets::read_one(Extension(engine), member.signed_in(), ticket).await
    };
    let conversation = match read_answer_or_why::<Asked>(opened).await {
        Ok(Asked { ticket }) => ticket,
        Err(refusal) => return failed(refusal.status, "common_error").into_response(),
    };
    let ticket = Opened {
        id: request
            .get_path("ticket_id")
            .unwrap_or_default()
            .to_string(),
        replies: format!("/me/tickets/{ticket_id}/reply"),
        reason: conversation.reason.unwrap_or_default(),
        messages: conversation
            .messages
            .into_iter()
            .map(Message::from)
            .collect(),
        text: kept_texts(TEXTS),
    };
    render_page(request, TICKET, None, "ticket", &ticket)
}

/// `POST /me/tickets/{ticket_id}/reply`: the page puts the message after the others.
pub async fn reply(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let written = send_reply(engine, &member, &request).await;
    let written = written.map_err(|status| failed(status, "common_error"));
    answer(request, written, "toast_reply_sent", |request, message| {
        render_page(request, MESSAGE, None, "message", &message)
    })
    .await
}

async fn send_reply(
    engine: AEngine,
    member: &Member,
    request: &Page,
) -> Result<Message, StatusCode> {
    let form = accepted::<AskerReply>(request, AskerReply::NAME).await;
    let form = form.map_err(|failure: Failure| failure.into_response().status())?;
    let content = form.cleaned::<String>("content").unwrap_or_default();
    let sent = async {
        let ticket = path_with(
            "ticket_id",
            request.get_path("ticket_id").unwrap_or_default(),
        )?;
        let body = JsonBody(json!({ "content": content }));
        tickets::reply(Extension(engine), member.signed_in(), ticket, body).await
    };
    let sent = written_by(sent).await;
    let mut sent = sent.map_err(|failure| failure.into_response().status())?;
    from_value::<SavedMessage>(sent["message"].take())
        .map(Message::from)
        .map_err(|_| StatusCode::BAD_GATEWAY)
}
