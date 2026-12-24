//! What the buttons of the inbox do. The answer to a request of the team is the bot's: it
//! changes roles and writes to the member.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{Decision, PATH, show};
use base::{
    auth::signed_in::SignedIn,
    common::web::{request::JsonBody, response::Failure},
};
use entities::notification::{Column, Entity};
use member_notifications as notifications;
use pages_core::dashboard::{
    communication::answers::{from_bot, written_by},
    shared::{
        forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
        page::{
            member_visit::{OwnVisit, Visit},
            opened_page::OpenedPage,
        },
        writing::translated_texts::text,
    },
};

/// `POST /notifications/read-all?guild=`: of one server, or of all.
pub async fn read_all(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let guild_id = request.get_query("guild").filter(|id| !id.is_empty());
            let sent = guild_id.map_or_else(|| json!({}), |id| json!({ "guildId": id }));
            written_by(notifications::read_all(
                visit.engine(),
                SignedIn(visit.member.session.clone()),
                JsonBody(sent),
            ))
            .await
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| "")).await
}

/// `POST /notifications/{notification_id}/{deed}`
pub async fn act_on_notification(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request
        .get_path("notification_id")
        .unwrap_or_default()
        .to_string();
    let deed = request.get_path("deed").unwrap_or_default().to_string();
    let written = match check_action(&request).await {
        Ok(()) => match deed.as_str() {
            "read" => change(&visit, &id, "read", true).await,
            "unread" => change(&visit, &id, "read", false).await,
            "archive" => change(&visit, &id, "archived", true).await,
            "restore" => change(&visit, &id, "archived", false).await,
            "delete" => {
                let member = SignedIn(visit.member.session.clone());
                let removed = notifications::remove(visit.engine(), member, Path(id));
                written_by(removed).await.map(|_| "")
            }
            "approve" => decide(&engine, &visit, &id, "APPROVED").await,
            "reject" => decide(&engine, &visit, &id, "REJECTED").await,
            _ => return Ok(StatusCode::NOT_FOUND.into_response()),
        },
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written).await
}

async fn change(
    visit: &Visit,
    id: &str,
    field: &str,
    value: bool,
) -> Result<&'static str, Failure> {
    let changed = notifications::update(
        visit.engine(),
        SignedIn(visit.member.session.clone()),
        Path(id.to_string()),
        JsonBody(json!({ field: value })),
    );
    written_by(changed).await.map(|_| "")
}

/// Answers the absence or the resignation the notification asks about, on its own
/// server, then puts the notification away.
async fn decide(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    answer: &str,
) -> Result<&'static str, Failure> {
    let entry = Entity::find()
        .filter(Column::Id.eq(id))
        .filter(Column::UserId.eq(visit.member.session.user_id.as_str()))
        .one(&engine.db)
        .await?;
    let Some(Decision { url, field }) = entry.as_ref().and_then(Decision::asked_by) else {
        let why = t("api.notification_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    visit
        .send_to_bot_at(Method::PATCH, &url, &json!({ field: answer }))
        .await
        .map_err(from_bot)?;
    if change(visit, id, "archived", true).await.is_err() {
        tracing::warn!(id, "notification répondue mais non archivée");
    }
    Ok("ntf_qa_done")
}

/// The inbox once written, which says so when there is something to say; or why it was
/// refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<&str, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let said = match written {
        Ok("") => String::new(),
        Ok(said) => text(said),
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let page = show(engine, visit, request, &opened.asked()).await?;
    Ok(if said.is_empty() {
        page
    } else {
        with_failure_message(page, &said)
    })
}
