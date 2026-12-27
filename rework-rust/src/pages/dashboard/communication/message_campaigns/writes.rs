//! What the page changes, by the routes of `guild::campaigns::changes`. The bot alone
//! counts the audience: it knows the members.
use runique::{
    axum::extract::RawQuery,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use super::{PATH, Step, StepFields, WINDOW_TEXTS, show};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::{ask_bot, written_by},
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_campaigns::{
    changes,
    formulaires::{CampaignAudience, CampaignDetails, free_step},
};
use page_seasons::instant;
use tools::{
    answers::route_answers::path_with,
    forms::{
        form_choices::Choice,
        htmx_forms::{
            check_action, is_from_htmx, leaving_for, moved_to, refused, saved_form, why_refused,
            with_failure_message,
        },
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const STEP: &str = "pages/dashboard/communication/_campaign_step.html";
const AUDIENCE: &str = "pages/dashboard/communication/_campaign_audience.html";

/// A message added to the form.
#[derive(Serialize)]
struct NewStep {
    step: StepFields,
    form: StepChoices,
    text: &'static Texts,
}

#[derive(Serialize)]
struct StepChoices {
    channels: Vec<Choice>,
}

#[derive(Serialize)]
struct Audience {
    count: String,
    names: String,
}

/// `POST /campaigns/messages/new`
pub async fn create_campaign(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match campaign_in(&engine, &visit, &request).await {
        Ok(sent) => {
            let member = visit.member.clone();
            written_by(changes::create(visit.engine(), member, JsonBody(sent))).await
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written, "camp_created").await
}

/// `POST /campaigns/messages/{campaign_id}/{deed}`: `save`, `launch`, `cancel`, `draft`
/// or `remove`.
pub async fn change_campaign(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request
        .get_path("campaign_id")
        .unwrap_or_default()
        .to_string();
    let (written, said) = match request.get_path("deed") {
        Some("save") => (save(&engine, &visit, &request, &id).await, "camp_updated"),
        Some("launch") => (
            set_status(&visit, &request, &id, "SCHEDULED").await,
            "camp_status_updated",
        ),
        Some("cancel") => (
            set_status(&visit, &request, &id, "CANCELLED").await,
            "camp_status_updated",
        ),
        Some("draft") => (
            set_status(&visit, &request, &id, "DRAFT").await,
            "camp_status_updated",
        ),
        Some("remove") => (remove(&visit, &request, &id).await, "camp_deleted"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, said).await
}

/// `GET /campaigns/steps/new`: one more message, after those in the form.
pub async fn new_step(RawQuery(query): RawQuery, visit: Visit, request: Page) -> Response {
    let at = free_step(&query.unwrap_or_default());
    let channels = server_choices::writable_channels(&visit).await;
    let row = NewStep {
        step: Step::default().fields(at),
        form: StepChoices {
            channels: channels.unwrap_or_default(),
        },
        text: kept_texts(WINDOW_TEXTS),
    };
    render_page(request, STEP, None, "added", &row)
}

/// `POST /campaigns/audience`: how many members the campaign being written reaches, and
/// the first of them.
pub async fn count_audience(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = request.form::<CampaignAudience>(CampaignDetails::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form().body(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let path = format!("{PATH}/audience-preview");
    let counted = ask_bot(&visit, Method::POST, &path, &sent).await?;
    let count = counted["count"].as_u64().unwrap_or_default();
    let names: Vec<&str> = counted["sample"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|member| member["name"].as_str())
        .collect();
    let more = if count > names.len() as u64 {
        "…"
    } else {
        ""
    };
    let audience = Audience {
        count: text_with("camp_members", &[("count", &ToString::to_string(&count))]),
        names: format!("{}{more}", names.join(", ")),
    };
    Ok(render_page(request, AUDIENCE, None, "audience", &audience))
}

async fn save(engine: &AEngine, visit: &Visit, request: &Page, id: &str) -> Result<Value, Failure> {
    let sent = campaign_in(engine, visit, request).await?;
    let id = path_with("campaign_id", id)?;
    let member = visit.member.clone();
    written_by(changes::change(visit.engine(), member, id, JsonBody(sent))).await
}

async fn set_status(
    visit: &Visit,
    request: &Page,
    id: &str,
    status: &str,
) -> Result<Value, Failure> {
    check_action(request).await?;
    let id = path_with("campaign_id", id)?;
    let sent = JsonBody(json!({ "status": status }));
    let member = visit.member.clone();
    written_by(changes::change_status(visit.engine(), member, id, sent)).await
}

async fn remove(visit: &Visit, request: &Page, id: &str) -> Result<Value, Failure> {
    check_action(request).await?;
    let id = path_with("campaign_id", id)?;
    written_by(changes::remove(visit.engine(), visit.member.clone(), id)).await
}

/// The campaign written, as the route reads it.
async fn campaign_in(engine: &AEngine, visit: &Visit, request: &Page) -> Result<Value, Failure> {
    let form = request.form::<CampaignDetails>(CampaignDetails::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let zone = visit.timezone(engine).await?;
    let nothing = StrMap::default();
    let sent = request.prisme.checked_data().unwrap_or(&nothing);
    Ok(form.body(sent, |date| {
        // Left as it is, the route says that it isn't one.
        NaiveDateTime::parse_from_str(date, "%Y-%m-%dT%H:%M")
            .or_else(|_| NaiveDateTime::parse_from_str(date, "%Y-%m-%dT%H:%M:%S"))
            .map_or_else(
                |_| json!(date),
                |date| json!(instant(date, &zone).to_rfc3339()),
            )
    }))
}

/// The campaigns, which say `said`; or why it was refused, the window staying open.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let list = link_to(visit.guild_id(), PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &list).await);
    }
    // The form of the window says it by itself, then closes.
    let is_window = matches!(said, "camp_created" | "camp_updated");
    let said = text(said);
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(leaving_for(&request, &list));
    }
    let page = moved_to(show(engine, visit, request).await?, &list);
    Ok(if is_window {
        saved_form(page)
    } else {
        with_failure_message(page, &said)
    })
}
