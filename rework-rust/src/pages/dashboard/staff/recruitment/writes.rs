//! What the recruitment changes. The bot decides of the candidatures, which it tells
//! Discord and the candidate; the rest is written here. Each route checks by itself who
//! may write.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    CONTENT, NAME, PATH, TEMPLATE,
    google_forms::{MadeKey, first_questions},
    load,
};
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_recruitment::{
    candidatures,
    formulaires::{
        AcceptedCandidate, ApprovedCandidate, CandidatureNotes, NewForm, RecruitmentSettings,
        Refusal,
    },
    settings,
};
use guild_recruitment_forms::{self as recruitment_forms, api_keys};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{
            check_action, is_from_htmx, leaving_for, refused, saved_form, saying_failed,
            why_refused,
        },
        page::{
            member_visit::{OwnVisit, Visit, render_page},
            opened_page::OpenedPage,
        },
        writing::translated_texts::text,
    },
    staff::answers::{answer_of_write, from_bot},
};

/// The form `F` as it was sent, or the answer that says why it is refused.
macro_rules! sent {
    ($form:ty, $visit:expr, $request:expr) => {
        match ValidationForm::try_form($request.form::<$form>(<$form>::NAME), &$request).await {
            Ok(form) => form.into_form(),
            Err(form) => {
                let failure = why_refused(form.forms());
                return Ok(refuse(&$visit, &$request, failure).await);
            }
        }
    };
}

fn opened_page(visit: &Visit, request: &Page) -> OpenedPage {
    OpenedPage::of(visit, request, PATH)
}

async fn refuse(visit: &Visit, request: &Page, failure: Failure) -> Response {
    refused(request, failure, &opened_page(visit, request).address()).await
}

/// What the address calls `name`.
fn named(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_owned()
}

/// Has the bot change the candidature of the address.
async fn decide(visit: &Visit, request: &Page, body: &Value) -> Result<Value, Failure> {
    let id = named(request, "candidature_id");
    let path = format!("/recruitment/candidatures/{}", urlencoding::encode(&id));
    let decided = visit.send_to_bot(Method::PATCH, &path, body).await;
    decided.map_err(from_bot)
}

/// The page as it is after what was `done`.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Value, Failure>,
) -> Result<Response, Failure> {
    match done {
        Ok(_) => Ok(saved_form(
            show_page_again(engine, visit, request, None).await?,
        )),
        Err(failure) => Ok(refuse(visit, &request, failure).await),
    }
}

/// The page at the address the browser is at. `key`: the one just made, shown once.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    key: Option<MadeKey>,
) -> Result<Response, Failure> {
    let opened = opened_page(visit, &request);
    // Without htmx the key has to be on this page: another one couldn't show it.
    let is_alone = is_from_htmx(&request.headers);
    if !is_alone && key.is_none() {
        return Ok(leaving_for(&request, &opened.address()));
    }
    let Some((shell, page)) = load(engine, visit, opened.asked(), key).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(if is_alone {
        render_page(request, CONTENT, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// `POST /recruitment/candidatures/{candidature_id}/approve`: to the interview.
pub async fn approve(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(ApprovedCandidate, visit, request);
    let decided = decide(&visit, &request, &form.body()).await;
    answer(&engine, &visit, request, decided).await
}

/// `POST /recruitment/candidatures/{candidature_id}/reject`.
pub async fn reject(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    turn_down(engine, visit, request, "reject").await
}

/// `POST /recruitment/candidatures/{candidature_id}/fail`: after an interview.
pub async fn fail_candidature(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    turn_down(engine, visit, request, "oral_fail").await
}

async fn turn_down(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
    action: &str,
) -> Result<Response, Failure> {
    let form = sent!(Refusal, visit, request);
    let decided = decide(&visit, &request, &form.body(action)).await;
    answer(&engine, &visit, request, decided).await
}

/// `POST /recruitment/candidatures/{candidature_id}/pass`: to the next interview.
pub async fn pass_candidature(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let decided = decide(&visit, &request, &json!({ "action": "oral_pass" })).await;
    answer(&engine, &visit, request, decided).await
}

/// `POST /recruitment/candidatures/{candidature_id}/accept`: the last interview is
/// passed. The tutor is given next, to who is now in the staff.
pub async fn accept(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(AcceptedCandidate, visit, request);
    let decided = decide(&visit, &request, &form.body()).await;
    if let (Ok(_), Some(tutor)) = (&decided, form.tutor())
        && let Err(failure) = decide(&visit, &request, &tutor).await
    {
        // The candidate is accepted all the same: the page shows it.
        let why = match &failure {
            Failure::Refused(_, said) => said.get("error").and_then(Value::as_str),
            _ => None,
        };
        let why = why.map_or_else(|| text("save_failed"), str::to_owned);
        let part = show_page_again(&engine, &visit, request, None).await?;
        return Ok(saying_failed(part, &why));
    }
    answer(&engine, &visit, request, decided).await
}

/// `POST /recruitment/candidatures/{candidature_id}/notes`: the page stays as it is.
pub async fn write_notes(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let form = sent!(CandidatureNotes, visit, request);
    Ok(match decide(&visit, &request, &form.body()).await {
        Ok(_) if is_from_htmx(&request.headers) => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => leaving_for(&request, &opened_page(&visit, &request).address()),
        Err(failure) => refuse(&visit, &request, failure).await,
    })
}

/// `POST /recruitment/candidatures/{candidature_id}/delete`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "candidature_id");
    let removed = answer_of_write(async {
        let path = format!("/recruitment/candidatures/{}", urlencoding::encode(&id));
        let asked = visit.request_with(Method::DELETE, &path, &json!({}));
        let member = Own(visit.member.clone());
        let candidature = path_with("candidature_id", &id)?;
        candidatures::remove(visit.engine(), member, candidature, asked).await
    })
    .await;
    answer(&engine, &visit, request, removed).await
}

/// `POST /recruitment/settings`.
pub async fn change_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(RecruitmentSettings, visit, request);
    let changed = answer_of_write(async {
        let member = Own(visit.member.clone());
        settings::save_settings(visit.engine(), member, JsonBody(form.body())).await
    })
    .await;
    answer(&engine, &visit, request, changed).await
}

/// `POST /recruitment/google-forms`: with the key its script takes.
pub async fn create_form(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(NewForm, visit, request);
    let made = answer_of_write(async {
        let member = Own(visit.member.clone());
        let body = form.body(first_questions());
        recruitment_forms::create(visit.engine(), member, JsonBody(body)).await
    })
    .await;
    match made {
        Ok(made) => {
            let form = made.pointer("/form/id").and_then(Value::as_str);
            let key = MadeKey::of(form.unwrap_or_default(), &made);
            Ok(saved_form(
                show_page_again(&engine, &visit, request, key).await?,
            ))
        }
        Err(failure) => Ok(refuse(&visit, &request, failure).await),
    }
}

/// `POST /recruitment/google-forms/{form_id}/key`: a new one, the former stops at once.
pub async fn renew_key(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "form_id");
    let made = answer_of_write(async {
        let member = Own(visit.member.clone());
        api_keys::regenerate(visit.engine(), member, path_with("form_id", &id)?).await
    })
    .await;
    match made {
        Ok(made) => {
            let key = MadeKey::of(&id, &made);
            Ok(saved_form(
                show_page_again(&engine, &visit, request, key).await?,
            ))
        }
        Err(failure) => Ok(refuse(&visit, &request, failure).await),
    }
}

/// `POST /recruitment/google-forms/{form_id}/delete`.
pub async fn remove_form(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "form_id");
    let removed = answer_of_write(async {
        let member = Own(visit.member.clone());
        recruitment_forms::remove(visit.engine(), member, path_with("form_id", &id)?).await
    })
    .await;
    answer(&engine, &visit, request, removed).await
}
