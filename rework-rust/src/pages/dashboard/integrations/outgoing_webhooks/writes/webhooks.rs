//! The webhooks themselves, and their secret.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    PAGE_PART,
    attempts::{REFUSAL, read},
    here, show_failure, show_page_again,
};
use crate::{Asked, Shown, Window, show, show_window};
use base::common::web::{request::JsonBody, response::Failure};
use guild_outgoing_webhooks::{
    self as hooks,
    formulaires::{WebhookDetails, WebhookSwitch},
};
use pages_core::dashboard::shared::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, is_from_htmx, saved_form, why_refused},
    page::member_visit::{Visit, render_page},
    writing::translated_texts::text,
};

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
    let shown = shown_secret(created["secret"].take(), true);
    let page = show(&engine, &visit, request, &asked, shown).await?;
    let mut page = over_page(saved_form(page));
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
        return show_page_again(&engine, &visit, request, &asked, (true, text("owh_saved"))).await;
    }
    // The form says it, and closes its window.
    let page = show(&engine, &visit, request, &asked, None).await?;
    Ok(over_page(saved_form(page)))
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
        Err(form) => {
            return show_failure(&visit, &request, why_refused(form.forms()), &asked).await;
        }
    };
    let said = if is_on { "owh_resumed" } else { "owh_paused" };
    let sent = json!({ "enabled": is_on });
    match change(&visit, &asked, sent).await {
        Ok(_) => show_page_again(&engine, &visit, request, &asked, (true, text(said))).await,
        Err(failure) => show_failure(&visit, &request, failure, &asked).await,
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
        return show_failure(&visit, &request, failure, &asked).await;
    }
    let said = (true, text("owh_deleted"));
    show_page_again(&engine, &visit, request, &Asked::default(), said).await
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
        Err(failure) => show_failure(&visit, &request, failure, &asked).await,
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
        Err(failure) => show_failure(&visit, &request, failure, &asked).await,
    }
}

fn shown_secret(secret: Value, is_new: bool) -> Option<Shown> {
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
    match shown_secret(secret, is_new) {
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
        _ => show_failure(visit, &request, failure, asked).await,
    }
}
