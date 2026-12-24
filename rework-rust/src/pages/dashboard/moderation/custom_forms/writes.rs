//! What the page changes. A form is written and copied here; its settings, its
//! removal and the messages of the recruitment change what Discord shows: the bot
//! does them.
use chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    address_of, builder_of,
    cards::{Forms as ListedForms, Step},
    is_form_id, show, texts,
};
use base::{
    bot::relay::Refusal,
    common::web::{request::JsonBody, response::Failure},
};
use guild_core::{access::Own, language};
use guild_custom_forms::{
    self as custom_forms,
    formulaires::{FormSetting, MOST_STEPS, NewForm, RecruitmentSteps, StatusPanel},
};
use page_planning::clock::Clock;
use pages_core::dashboard::{
    moderation::answers::from_bot,
    shared::{
        answers::route_answers::{path_with, query_in, read_answer, read_answer_or_why},
        forms::htmx_forms::{check_action, is_from_htmx, leaving_for, refused, why_refused},
        page::member_visit::{OwnVisit, Visit, render_page},
        writing::translated_texts::{Texts, text_with, texts as read_texts},
    },
};

const STEP: &str = "pages/dashboard/moderation/_custom_form_step.html";

/// `/language`, the one of the bot on the server.
#[derive(Deserialize)]
struct Language {
    locale: String,
}

/// The form of the address; `None` for what can't be one.
fn form_in(request: &Page) -> Option<String> {
    let id = request.get_path("form")?;
    (!id.is_empty() && is_form_id(id)).then(|| id.to_string())
}

/// `POST /forms`: a form with its first question, then opened where it is built.
pub async fn create_form(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let back = address_of(visit.guild_id());
    let form = request.form::<NewForm>(NewForm::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &back).await),
    };
    let name = form.cleaned::<String>("name").unwrap_or_default();
    let description = form
        .cleaned::<String>("description")
        .filter(|description| !description.is_empty());
    let spoken: Option<Language> =
        read_answer(language::read(visit.engine(), visit.member.clone())).await;
    // Kept in the form: in the language of the server, not the reader's.
    let first_question = if spoken.is_some_and(|spoken| spoken.locale == "fr") {
        "Nom / Pseudo"
    } else {
        "Name / Username"
    };
    let sent = json!({
        "name": name,
        "description": description,
        "structure": {
            "title": name,
            "description": description.as_deref().unwrap_or_default(),
            "fields": [{
                "id": "field_name",
                "type": "short_text",
                "label": first_question,
                "required": true,
                "sectionIndex": 0,
            }],
        },
    });
    let created: Result<Value, Refusal> = read_answer_or_why(async {
        custom_forms::create(visit.engine(), Own(visit.member.clone()), JsonBody(sent)).await
    })
    .await;
    match created {
        Ok(answer) => {
            let id = answer["form"]["id"].as_str().unwrap_or_default();
            Ok(leaving_for(&request, &builder_of(visit.guild_id(), id)))
        }
        Err(refusal) => Ok(refused(&request, from_bot(refusal), &back).await),
    }
}

/// `POST /forms/{form}/settings`: the setting the page sent.
pub async fn save_setting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<FormSetting>(FormSetting::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let back = address_of(visit.guild_id());
            return Ok(refused(&request, why_refused(form.forms()), &back).await);
        }
    };
    let zone: Tz = visit.timezone(&engine).await?;
    let body = form.body(&request, |written_in, at| {
        let now = Utc::now();
        Clock { zone, now }.elsewhere(Some(written_in)).instant(at)
    });
    change(&engine, &visit, request, &body).await
}

/// `POST /forms/{form}/switches/{setting}/{state}`: `on` or `off`.
pub async fn change_switch(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let setting = match request.get_path("setting") {
        Some("recruitment") => "isRecruitment",
        Some("discord") => "requiresDiscordAuth",
        Some("active") => "isActive",
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let is_on = request.get_path("state") == Some("on");
    change(&engine, &visit, request, &json!({ setting: is_on })).await
}

/// `POST /forms/{form}/steps`: what recruiting with it goes through.
pub async fn save_steps(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<RecruitmentSteps>(RecruitmentSteps::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let back = address_of(visit.guild_id());
            return Ok(refused(&request, why_refused(form.forms()), &back).await);
        }
    };
    let body = form.body(&request);
    change(&engine, &visit, request, &body).await
}

/// `components/custom_forms/card.html`, a step added.
#[derive(Serialize)]
struct NewStep {
    step: Step,
    text: Texts,
}

/// `GET /forms/{form}/steps/new`: one more, beside those in the query.
pub async fn new_step(Query(written): Query<StrMap>, _visit: Visit, request: Page) -> Response {
    let used = written
        .keys()
        .filter_map(|name| RecruitmentSteps::number_in(name));
    let used: Vec<usize> = used.collect();
    if used.len() >= MOST_STEPS {
        return StatusCode::NO_CONTENT.into_response();
    }
    let next = used.iter().max().map_or(0, |last| last + 1);
    let added = NewStep {
        step: Step::of(next, String::new(), false),
        text: read_texts(texts::STEP),
    };
    render_page(request, STEP, None, "added", &added)
}

/// Sends `body`, what changes of the form of the address.
async fn change(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    body: &Value,
) -> Result<Response, Failure> {
    let Some(id) = form_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let path = format!("/custom-forms/{id}");
    let changed = visit.send_to_bot(Method::PATCH, &path, body).await;
    answer(engine, visit, request, changed).await
}

/// `POST /forms/{form}/change/{change}`: `duplicate` or `delete`.
pub async fn change_form(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let Some(id) = form_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let changed = match request.get_path("change") {
        Some("duplicate") => copy(&visit, &id).await,
        Some("delete") => {
            let path = format!("/custom-forms/{id}");
            visit.send_to_bot(Method::DELETE, &path, &json!({})).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, changed).await
}

async fn copy(visit: &Visit, id: &str) -> Result<Value, Refusal> {
    let copied: Value = read_answer_or_why(async {
        let path = path_with("form_id", id)?;
        custom_forms::read_one(visit.engine(), visit.member.clone(), path).await
    })
    .await?;
    let name = copied["form"]["name"].as_str().unwrap_or_default();
    let sent = json!({ "name": text_with("cf_copy_name", &[("name", name)]) });
    read_answer_or_why(async {
        let path = path_with("form_id", id)?;
        let member = Own(visit.member.clone());
        custom_forms::duplicate(visit.engine(), member, path, JsonBody(sent)).await
    })
    .await
}

/// `POST /forms/panels`, for a new message, and `/forms/panels/{panel}`.
pub async fn save_panel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let listed: Option<ListedForms> = read_answer(async {
        let all = query_in("/custom-forms")?;
        custom_forms::read(visit.engine(), visit.member.clone(), all).await
    })
    .await;
    let forms = listed.map(|listed| listed.forms).unwrap_or_default();
    let mut form = request.form::<StatusPanel>(StatusPanel::NAME);
    form.offer(forms.into_iter().map(|form| (form.id, form.name)).collect());
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let back = address_of(visit.guild_id());
            return Ok(refused(&request, why_refused(form.forms()), &back).await);
        }
    };
    let (method, path) = match request.get_path("panel") {
        Some(id) => (Method::PATCH, panel_at(id)),
        None => (Method::POST, "/recruitment/panels".to_string()),
    };
    let saved = visit.send_to_bot(method, &path, &form.body()).await;
    answer(&engine, &visit, request, saved).await
}

/// `POST /forms/panels/{panel}/delete`
pub async fn remove_panel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = panel_at(request.get_path("panel").unwrap_or_default());
    let removed = visit.send_to_bot(Method::DELETE, &path, &json!({})).await;
    answer(&engine, &visit, request, removed).await
}

fn panel_at(id: &str) -> String {
    format!("/recruitment/panels/{}", urlencoding::encode(id))
}

/// The page once it is written, or why it isn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Refusal>,
) -> Result<Response, Failure> {
    let page = address_of(visit.guild_id());
    match written {
        Err(refusal) => Ok(refused(&request, from_bot(refusal), &page).await),
        Ok(_) if is_from_htmx(&request.headers) => show(engine, visit, request).await,
        Ok(_) => Ok(Redirect::to(&page).into_response()),
    }
}
