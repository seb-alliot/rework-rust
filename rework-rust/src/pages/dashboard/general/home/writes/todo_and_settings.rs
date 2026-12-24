//! What is put aside, a notification read, the language and the time of the server.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
};

use super::{PATH, accepted, block_again, failure_with_text, layouts::Panels};
use crate::{Opened, PutAside, Saved, TodoPart, texts::TEXTS};
use base::{
    auth::signed_in::SignedIn,
    common::web::{request::JsonBody, response::Failure},
};
use formulaires::server_settings::{BotLanguage, TimeZone};
use guild_core::timezone;
use guild_preferences as preferences;
use member_notifications as notifications;
use pages_core::dashboard::{
    communication::answers::{ask_bot, written_by},
    shared::{
        forms::htmx_forms::{check_action, is_from_htmx, leaving_for, refused},
        page::{
            member_visit::{OwnVisit, Visit, render_page},
            opened_page::OpenedPage,
        },
        writing::translated_texts::texts,
    },
};

const TODO: &str = "pages/dashboard/general/_home_todo.html";

/// The id of the form the menus of the to-do list send.
pub const TODO_FORM: &str = "home-todo-change";

/// `POST /home/todo/{deed}?key=&count=`: a subject or a step put aside, or all of them
/// shown again.
pub async fn put_task_aside(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let deed = request.get_path("deed").unwrap_or_default().to_string();
    let asked = |name: &str| {
        let value = request.get_query(name);
        value.map(|value| value.to_string()).unwrap_or_default()
    };
    let (key, count) = (asked("key"), asked("count").parse().unwrap_or_default());
    if !PutAside::default().change(&deed, &key, count) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let opened_page = OpenedPage::of(&visit, &request, PATH);
    let written = async {
        check_action(&request).await?;
        let user_id = &visit.member.session.user_id;
        let change = |saved: Value| {
            let mut aside: PutAside = serde_json::from_value(saved).unwrap_or_default();
            aside.change(&deed, &key, count);
            json!(aside)
        };
        preferences::change_home_todo(&engine, visit.guild_id(), user_id, change).await?;
        Ok::<_, Failure>(())
    };
    if let Err(failure) = written.await {
        let failure = failure_with_text("home_todo_save_error", failure);
        return Ok(refused(&request, failure, &opened_page.address()).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(opened_page.again(&request, "").await);
    }
    let Some(opened) = Opened::read(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let aside = Saved::read(&engine, &visit).await?.aside;
    let (todo, summary) = opened.waiting(&engine, &visit, aside).await;
    let part = TodoPart {
        todo,
        summary,
        is_part: true,
        text: texts(TEXTS),
    };
    Ok(render_page(request, TODO, None, "home", &part))
}

/// `POST /home/notifications/{notification_id}/read?layout=`
pub async fn read_notification(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request.get_path("notification_id").unwrap_or_default();
    let written = async {
        check_action(&request).await?;
        let read = notifications::update(
            visit.engine(),
            SignedIn(visit.member.session.clone()),
            Path(id.to_string()),
            JsonBody(json!({ "read": true })),
        );
        written_by(read).await
    };
    let written = written.await;
    block_again(&engine, &visit, request, written.map(|_| None), true).await
}

/// `POST /home/language?layout=`
pub async fn save_language(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = async {
        let form = accepted::<BotLanguage>(&request, BotLanguage::NAME).await?;
        // None is that of the Discord server.
        let body = json!({ "language": form.cleaned::<String>("language") });
        ask_bot(&visit, Method::PATCH, "/language", &body).await
    };
    let written = written.await.map(|answer| Some(Panels::of(&answer)));
    block_again(&engine, &visit, request, written, false).await
}

/// `POST /home/timezone`: every date of the page follows, so that it is opened again.
pub async fn save_timezone(visit: Visit, request: Page) -> Result<Response, Failure> {
    let opened = OpenedPage::of(&visit, &request, PATH);
    let written = async {
        let form = accepted::<TimeZone>(&request, TimeZone::NAME).await?;
        let body = JsonBody(json!({ "timezone": form.cleaned::<String>("timezone") }));
        written_by(timezone::save_timezone(
            visit.engine(),
            visit.member.clone(),
            body,
        ))
        .await
    };
    Ok(match written.await {
        Ok(_) => leaving_for(&request, &opened.address()),
        Err(failure) => refused(&request, failure, &opened.address()).await,
    })
}
