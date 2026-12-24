//! What the pages of the tutoring change. The bot opens a tutoring, notes an objective,
//! a report and the decision: it gives the roles and tells them on Discord. The rest is
//! written here. Each route checks by itself who manages the tutoring, coaches it or
//! follows it.
mod missions_and_log;
mod objectives;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    success,
};

use super::{Asked, PATH, PROGRAMS, show};
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_tutoring::{
    formulaires::{NewTutoring, TutoringChanges, TutoringDecision, TutoringSettings},
    settings, tutoring_changes,
};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{
            check_action, is_from_htmx, leaving_for, moved_to, refused, saved_form, why_refused,
            with_failure_message,
        },
        page::{
            member_visit::{OwnVisit, Visit},
            page_links::link_to,
        },
        writing::translated_texts::text,
    },
    staff::answers::{answer_of_write, from_bot},
};

pub use missions_and_log::{add_log, add_mission, add_report, open_missions};
pub use objectives::{note_objective, remove_objective, save_objective};

/// `POST /tutoring`: opens a tutoring, then its page.
pub async fn create(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let home = address_of(&visit, "");
    let form = request.form::<NewTutoring>(NewTutoring::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &home).await),
    };
    let path = format!("{PATH}/periods");
    let opened = visit.send_to_bot(Method::POST, &path, &form.body()).await;
    match opened {
        Ok(opened) => {
            let id = opened["period"]["id"].as_str().unwrap_or_default();
            Ok(leaving_for(&request, &address_of(&visit, id)))
        }
        Err(refusal) => Ok(refused(&request, from_bot(refusal), &home).await),
    }
}

/// `POST /tutoring/programs/rhythm`: a length, written as soon as it changes. The page
/// already shows it.
pub async fn change_rhythm(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let here = address_of(&visit, PROGRAMS);
    let form = request.form::<TutoringSettings>(TutoringSettings::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let own = Own(visit.member.clone());
    let changed = answer_of_write(settings::configure(
        visit.engine(),
        own,
        JsonBody(form.body()),
    ));
    Ok(match changed.await {
        Err(failure) => refused(&request, failure, &here).await,
        Ok(_) if is_from_htmx(&request.headers) => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => Redirect::to(&here).into_response(),
    })
}

/// `POST /tutoring/{view}/decision`: how it ends.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = tutoring_in(&request);
    let form = request.form::<TutoringDecision>(TutoringDecision::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &address_of(&visit, &id)).await);
        }
    };
    let path = format!("{}/decision", at_bot(&id));
    let ended = visit.send_to_bot(Method::POST, &path, &form.body()).await;
    let said = Some(if form.passes() {
        "tu_decision_passed_done"
    } else {
        "tu_decision_failed_done"
    });
    answer(&engine, &visit, request, &id, ended.map_err(from_bot), said).await
}

/// `POST /tutoring/{view}/details`: the tutor, the length and what it aims at.
pub async fn change_details(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = tutoring_in(&request);
    let form = request.form::<TutoringChanges>(TutoringChanges::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &address_of(&visit, &id)).await);
        }
    };
    let changed = answer_of_write(async {
        let own = Own(visit.member.clone());
        let path = path_with("period_id", &id)?;
        tutoring_changes::change(visit.engine(), own, path, JsonBody(form.body())).await
    })
    .await;
    answer(&engine, &visit, request, &id, changed, None).await
}

/// `POST /tutoring/{view}/delete`: then the home.
pub async fn remove(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = tutoring_in(&request);
    let removed = answer_of_write(async {
        let own = Own(visit.member.clone());
        tutoring_changes::remove(visit.engine(), own, path_with("period_id", &id)?).await
    })
    .await;
    Ok(match removed {
        Ok(_) => leaving_for(&request, &address_of(&visit, "")),
        Err(failure) => refused(&request, failure, &address_of(&visit, &id)).await,
    })
}

fn tutoring_in(request: &Page) -> String {
    request.get_path("view").unwrap_or_default().to_string()
}

/// A tutoring in the API of the bot.
fn at_bot(id: &str) -> String {
    format!("{PATH}/periods/{}", urlencoding::encode(id))
}

/// The address of a view; the home's name is empty.
fn address_of(visit: &Visit, view: &str) -> String {
    let home = link_to(visit.guild_id(), PATH);
    if view.is_empty() {
        home
    } else {
        format!("{home}/{}", urlencoding::encode(view))
    }
}

/// The view as it is now, its modal closed; or why nothing was `written`. `said`: the
/// name of a text.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    view: &str,
    written: Result<Value, Failure>,
    said: Option<&str>,
) -> Result<Response, Failure> {
    let here = address_of(visit, view);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &here).await);
    }
    let said = said.map(text);
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&here).into_response());
    }
    let part = show(engine, visit, request, view, &Asked::default()).await?;
    let part = moved_to(part, &here);
    Ok(match said {
        Some(said) => with_failure_message(part, &said),
        None => saved_form(part),
    })
}
