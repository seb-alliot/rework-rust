//! What the buttons of the inbox do. The answer to a request of the team is given
//! on the server it was made on, by the rules of its absences or its resignations.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{
    PATH,
    notification::{AskedFor, Decision},
    show,
};
use base_auth::signed_in::SignedIn;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::written_by,
    visit::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
};
use entities_settings::notification::Entity;
use guild_staff::team::resignation_changes;
use member_notifications as notifications;
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
    writing::translated_texts::text,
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
    let entry = search!(Entity => Id eq id, UserId eq visit.member.session.user_id.as_str())
        .first(&engine.db)
        .await?;
    let Some(decision) = entry.as_ref().and_then(Decision::asked_by) else {
        let why = t("api.notification_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    decision.send(visit, answer).await?;
    if change(visit, id, "archived", true).await.is_err() {
        tracing::warn!(id, "notification répondue mais non archivée");
    }
    Ok("ntf_qa_done")
}

impl Decision {
    /// Passes the gate of the server the request was made on, then its rule.
    async fn send(self, visit: &Visit, answer: &str) -> Result<(), Failure> {
        let Self {
            guild_id,
            id,
            about,
        } = self;
        match about {
            AskedFor::Absence => {
                let path = format!("/absences/{id}");
                let member = visit.own_writing_on(&guild_id, Method::PATCH, &path);
                let member = member.await?;
                let absence = path_with("absence_id", &id)?;
                let sent = JsonBody(json!({ "status": answer }));
                let decided = guild_absences::decide(visit.engine(), member, absence, sent);
                written_by(decided).await?;
            }
            AskedFor::Resignation => {
                let path = format!("/staff/resignations/{id}");
                let member = visit.writing_on(&guild_id, Method::PATCH, &path).await?;
                let resignation = path_with("resignation_id", &id)?;
                let sent = JsonBody(json!({ "action": answer }));
                let decided =
                    resignation_changes::decide(visit.engine(), member, resignation, sent);
                written_by(decided).await?;
            }
        }
        Ok(())
    }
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
