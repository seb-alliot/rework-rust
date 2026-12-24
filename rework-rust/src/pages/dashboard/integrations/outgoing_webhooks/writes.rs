//! What the page changes and sends: `guild::outgoing_webhooks` writes it all, and checks
//! the rights by itself.
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, PATH, Shown, Window, show, show_window};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::outgoing_webhooks::{WebhookDetails, WebhookSwitch},
    guild::outgoing_webhooks as hooks,
    pages::dashboard::shared::{
        htmx_forms::{
            check_action, is_from_htmx, moved_to, refused, saved, saying, saying_failed,
            why_refused,
        },
        member_visit::{Visit, render_page},
        page_links::link_to,
        refusal_texts,
        route_answers::{path_of, path_with, read_answer_or_why, read_long_answer_or_say},
        translated_texts::{text, text_with},
    },
};

/// Where the window of the form says why it is refused, and where the form goes by
/// itself.
const REFUSAL: &str = "pages/dashboard/integrations/_webhook_refusal.html";
/// The part of the page, once the form is taken.
const PAGE_PART: &str = "#outgoing-webhooks";

/// `POST /webhooks`. Its secret opens over it once it is made.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked::default();
    let form = request.form::<WebhookDetails>(WebhookDetails::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return say_in_form(&visit, request, failure, &asked).await;
        }
    };
    let details = JsonBody(form.body());
    let created = hooks::create(visit.engine(), visit.member.clone(), details);
    let mut created = match read(created).await {
        Ok(created) => created,
        Err(failure) => return say_in_form(&visit, request, failure, &asked).await,
    };
    let asked = Asked {
        id: created["webhook"]["id"].as_str().map(str::to_string),
        ..Asked::default()
    };
    let here = here(&visit, &asked);
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&here).into_response());
    }
    let shown = shown(created["secret"].take(), true);
    let page = show(&engine, &visit, request, &asked, shown).await?;
    let mut page = over_page(saved(page));
    // The list stays behind it, for the browser too.
    if let Ok(here) = HeaderValue::from_str(&here) {
        page.headers_mut().insert("hx-push-url", here);
    }
    Ok(page)
}

/// `POST /webhooks/{webhook_id}`: its name, its address and what it hears.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked::by(&request);
    let form = request.form::<WebhookDetails>(WebhookDetails::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return say_in_form(&visit, request, failure, &asked).await;
        }
    };
    if let Err(failure) = change(&visit, &asked, form.body()).await {
        return say_in_form(&visit, request, failure, &asked).await;
    }
    if !is_from_htmx(&request.headers) {
        return done(&engine, &visit, request, &asked, (true, text("owh_saved"))).await;
    }
    // The form says it, and closes its window.
    let page = show(&engine, &visit, request, &asked, None).await?;
    Ok(over_page(saved(page)))
}

/// `POST /webhooks/{webhook_id}/switch`.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked::by(&request);
    let form = request.form::<WebhookSwitch>(WebhookSwitch::NAME);
    let is_on = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form().is_on(),
        Err(form) => return back(&visit, &request, why_refused(form.forms()), &asked).await,
    };
    let said = if is_on { "owh_resumed" } else { "owh_paused" };
    let sent = json!({ "enabled": is_on });
    match change(&visit, &asked, sent).await {
        Ok(_) => done(&engine, &visit, request, &asked, (true, text(said))).await,
        Err(failure) => back(&visit, &request, failure, &asked).await,
    }
}

async fn change(visit: &Visit, asked: &Asked, sent: Value) -> Result<Value, Failure> {
    let id = asked.id.as_deref().unwrap_or_default();
    read(async {
        let hook = path_with("webhook_id", id)?;
        hooks::change(visit.engine(), visit.member.clone(), hook, JsonBody(sent)).await
    })
    .await
}

/// `POST /webhooks/{webhook_id}/remove`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked::by(&request);
    let id = asked.id.as_deref().unwrap_or_default();
    let removed = read(async {
        let hook = path_with("webhook_id", id)?;
        hooks::remove(visit.engine(), visit.member.clone(), hook).await
    })
    .await;
    if let Err(failure) = removed {
        return back(&visit, &request, failure, &asked).await;
    }
    let said = (true, text("owh_deleted"));
    done(&engine, &visit, request, &Asked::default(), said).await
}

/// `POST /webhooks/{webhook_id}/secret`: shows it. The journal keeps who saw it.
pub async fn reveal(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked::by(&request);
    let id = asked.id.as_deref().unwrap_or_default();
    match hooks::reveal(&engine.db, &visit.member, id).await {
        Ok(secret) => Ok(show_secret(&visit, request, &asked, json!(secret), false)),
        Err(failure) => back(&visit, &request, failure, &asked).await,
    }
}

/// `POST /webhooks/{webhook_id}/secret/rotate`: another one, shown at once.
pub async fn rotate(visit: Visit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked::by(&request);
    let id = asked.id.as_deref().unwrap_or_default();
    let made = read(async {
        let hook = path_with("webhook_id", id)?;
        hooks::rotate_secret(visit.engine(), visit.member.clone(), hook).await
    })
    .await;
    match made {
        Ok(mut made) => {
            let secret = made["secret"].take();
            Ok(show_secret(&visit, request, &asked, secret, true))
        }
        Err(failure) => back(&visit, &request, failure, &asked).await,
    }
}

fn shown(secret: Value, is_new: bool) -> Option<Shown> {
    secret.as_str().map(|secret| Shown {
        secret: secret.to_string(),
        is_new,
    })
}

/// The window of the secret, which only a script opens: without one, the page.
fn show_secret(
    visit: &Visit,
    request: Page,
    asked: &Asked,
    secret: Value,
    is_new: bool,
) -> Response {
    match shown(secret, is_new) {
        Some(secret) if is_from_htmx(&request.headers) => {
            show_window(request, &Window::of_secret(secret))
        }
        _ => Redirect::to(&here(visit, asked)).into_response(),
    }
}

/// `fragment` in the place of the part of the page, where the form asked for its refusal.
fn over_page(mut fragment: Response) -> Response {
    let headers = fragment.headers_mut();
    headers.insert("hx-retarget", HeaderValue::from_static(PAGE_PART));
    headers.insert("hx-reswap", HeaderValue::from_static("outerHTML show:none"));
    fragment
}

/// Why the form is refused, said in its window, which stays as it is.
async fn say_in_form(
    visit: &Visit,
    request: Page,
    failure: Failure,
    asked: &Asked,
) -> Result<Response, Failure> {
    let why = match &failure {
        Failure::Refused(_, said) => said["error"].as_str().map(str::to_string),
        _ => None,
    };
    match why {
        Some(why) if is_from_htmx(&request.headers) => {
            Ok(render_page(request, REFUSAL, None, "why", &why))
        }
        _ => back(visit, &request, failure, asked).await,
    }
}

/// `POST /webhooks/{webhook_id}/test`: sends the test event.
pub async fn test(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked::by(&request);
    let id = asked.id.as_deref().unwrap_or_default();
    let sent = read_long_answer_or_say::<Value>(async {
        let hook = path_with("webhook_id", id)?;
        hooks::test(visit.engine(), visit.member.clone(), hook).await
    })
    .await;
    tell_attempt(&engine, &visit, request, asked, sent).await
}

/// `POST /webhooks/{webhook_id}/deliveries/{delivery_id}/redeliver`.
pub async fn send_again(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked {
        delivery: request.get_path("delivery_id").map(str::to_string),
        ..Asked::by(&request)
    };
    let named = json!({
        "webhook_id": asked.id,
        "delivery_id": asked.delivery,
    });
    let sent = read_long_answer_or_say::<Value>(async {
        hooks::send_again(visit.engine(), visit.member.clone(), path_of(named)?).await
    })
    .await;
    tell_attempt(&engine, &visit, request, asked, sent).await
}

/// Says what became of what was sent, over the log that now holds it.
async fn tell_attempt(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
    sent: Result<Value, String>,
) -> Result<Response, Failure> {
    let result = match sent {
        Ok(mut sent) => sent["result"].take(),
        Err(why) => {
            let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
            return back(visit, &request, failure, &asked).await;
        }
    };
    let is_received = result["ok"] == true;
    let code = result["responseStatus"].as_i64();
    let said = match code {
        _ if is_received => text_with(
            "owh_attempt_ok",
            &[
                ("status", &code.unwrap_or(0).to_string()),
                ("ms", &result["durationMs"].to_string()),
            ],
        ),
        Some(code) => text_with("owh_attempt_http_error", &[("status", &code.to_string())]),
        None => {
            let why = result["responseBody"].as_str().unwrap_or_default();
            text_with("owh_attempt_network_error", &[("reason", why)])
        }
    };
    done(engine, visit, request, &asked, (is_received, said)).await
}

async fn read(answer: impl Future<Output = Result<Response, Failure>>) -> Result<Value, Failure> {
    let answer = read_answer_or_why::<Value>(answer).await;
    answer.map_err(|refusal| Failure::refused(refusal.status, &refusal_texts::why(refusal)))
}

/// The address of the page as `asked`.
fn here(visit: &Visit, asked: &Asked) -> String {
    asked.address(&link_to(visit.guild_id(), PATH))
}

async fn back(
    visit: &Visit,
    request: &Page,
    failure: Failure,
    asked: &Asked,
) -> Result<Response, Failure> {
    Ok(refused(request, failure, &here(visit, asked)).await)
}

/// The page as it is now, for htmx; else it is opened again. Says whether it went
/// well.
async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    (is_well, said): (bool, String),
) -> Result<Response, Failure> {
    let here = here(visit, asked);
    if !is_from_htmx(&request.headers) {
        if is_well {
            success!(request.notices => said);
        } else {
            runique::error!(request.notices => said);
        }
        return Ok(Redirect::to(&here).into_response());
    }
    let part = moved_to(show(engine, visit, request, asked, None).await?, &here);
    Ok(if is_well {
        saying(part, &said)
    } else {
        saying_failed(part, &said)
    })
}
