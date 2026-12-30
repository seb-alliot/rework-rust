//! The voice channels members opened, changed by the bot that has them: each may only be
//! changed in its turn, and only that bot remembers it.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{ask, finish, in_path, said_by_the_bot};
use crate::{Asked, PATH, Tab};
use base_bot::relay::Refusal;
use base_redis::asked_of_bot::{self, Unanswered};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use forms_channels_management::{RenamedOpenChannel, ReservedOpenChannel};
use guild_channels::threads::auto_threads::{Doing, enter};
use tools::{
    answers::refusal_texts::{refused_by_bot, refused_saying, too_long},
    forms::htmx_forms::{check_action, refused, why_refused},
};

/// The module of the temporary channels, as the two bots share them.
const AUTO_THREAD: &str = "auto_thread";
/// The bot waits up to 2.5 seconds for a new name, and for what is under way on the
/// channel before that.
const LONGEST: Duration = Duration::from_secs(15);

/// `POST /channels-management/temp-voice/{channel_id}/{change}`: `rename`,
/// `reserve` or `close` a voice channel a member opened.
pub async fn change_open_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let asked = Asked {
        sub: Some("active".to_string()),
        ..Asked::default()
    };
    let back = asked.address(visit.guild_id(), Tab::TempVoice);
    let (name, body) = match in_path(&request, "change").as_str() {
        "rename" => {
            let form = request.form::<RenamedOpenChannel>(RenamedOpenChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    let name = form.cleaned::<String>("name").unwrap_or_default();
                    ("temp_voice_rename", json!({ "name": name }))
                }
                Err(form) => {
                    let failure = why_refused(form.forms());
                    return Ok(refused(&request, failure, &back).await);
                }
            }
        }
        "reserve" => {
            let form = request.form::<ReservedOpenChannel>(ReservedOpenChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => ("temp_voice_reserve", json!({ "roleId": form.role_id() })),
                Err(form) => {
                    let failure = why_refused(form.forms());
                    return Ok(refused(&request, failure, &back).await);
                }
            }
        }
        "close" => {
            check_action(&request).await?;
            ("temp_voice_close", json!({ "action": "DELETE" }))
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let id = in_path(&request, "channel_id");
    if let Err(failure) = change_in_bot(&engine, &visit, &id, name, body).await {
        return Ok(refused(&request, failure, &back).await);
    }
    finish(&engine, &visit, request, Tab::TempVoice, &asked, |part| {
        part
    })
    .await
}

/// Has the bot do `name`: the Rust one when it took the module over, else the TypeScript
/// one by its route, which reads the same `body`.
async fn change_in_bot(
    engine: &AEngine,
    visit: &Visit,
    channel_id: &str,
    name: &str,
    mut body: Value,
) -> Result<(), Failure> {
    let session = &visit.member.session;
    let route_body = body.clone();
    body["channelId"] = channel_id.into();
    body["user"] = session.username.as_str().into();
    body["userId"] = session.user_id.as_str().into();
    let guild_id = visit.guild_id();
    let answer = asked_of_bot::ask(engine, AUTO_THREAD, name, guild_id, body, LONGEST).await;
    let why = match answer {
        Ok(answer) => return refusal_in(&answer).map_or(Ok(()), |refusal| Err(told(refusal))),
        Err(Unanswered::NotTakenOver) => {
            let id = runique::urlencoding::encode(channel_id);
            let path = format!("{PATH}/temp-voice/channels/{id}");
            return ask(visit, Method::PATCH, &path, route_body)
                .await
                .map(|_| ());
        }
        Err(why) => why,
    };
    tracing::error!(
        ?why,
        guild_id,
        channel_id,
        name,
        "salon vocal non modifié par le bot"
    );
    Err(match why {
        // It may still do it.
        Unanswered::TooSlow => Failure::refused(StatusCode::GATEWAY_TIMEOUT, &too_long()),
        Unanswered::Failed(_) => without_words(StatusCode::INTERNAL_SERVER_ERROR),
        _ => without_words(StatusCode::SERVICE_UNAVAILABLE),
    })
}

/// Why the Rust bot changed nothing, in its answer; `None` once it is done.
fn refusal_in(answer: &Value) -> Option<Refusal> {
    let code = answer["code"].as_str()?.to_string();
    let status = answer["status"].as_u64();
    let status = status.and_then(|status| StatusCode::from_u16(u16::try_from(status).ok()?).ok());
    Some(Refusal {
        status: status.unwrap_or(StatusCode::CONFLICT),
        code: Some(code),
        message: answer["message"].as_str().map(str::to_string),
        params: None,
    })
}

fn told(refusal: Refusal) -> Failure {
    refused_saying(refusal, said_by_the_bot::refusal_text)
}

/// The page says what the status means.
fn without_words(status: StatusCode) -> Failure {
    refused_by_bot(Refusal {
        status,
        code: None,
        message: None,
        params: None,
    })
}
