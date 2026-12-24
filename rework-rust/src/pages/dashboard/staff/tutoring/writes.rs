//! What the pages of the tutoring change. The bot opens a tutoring, notes an objective,
//! a report and the decision: it gives the roles and tells them on Discord. The rest is
//! written here. Each route checks by itself who manages the tutoring, coaches it or
//! follows it.
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*, success};

use super::{
    Asked, PATH, PROGRAMS,
    answer::{Items, PeriodAnswer},
    period, programs, show,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::tutoring::{
        LogbookEntry, NewMission, NewTutoring, Objective, ObjectiveProgress, TutorReport,
        TutoringChanges, TutoringDecision, TutoringSettings,
    },
    guild::{
        access::Own,
        doing_lists::cards,
        tutoring::{objectives, settings, tutoring_changes},
    },
    pages::dashboard::{
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, leaving_for, moved_to, refused, saved, saying,
                why_refused,
            },
            member_visit::{OwnVisit, Visit},
            page_links::link_to,
            route_answers::{path_of, path_with, read_answer},
            translated_texts::text,
        },
        staff::answers::{from_bot, written},
    },
};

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
    let changed = written(settings::configure(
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

/// `POST /tutoring/programs/objectives/{item_id}`: changes an objective, or adds one
/// after the others when it is `new`.
pub async fn save_objective(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let here = address_of(&visit, PROGRAMS);
    let form = request.form::<Objective>(Objective::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let mut body = form.body();
    match request.get_path("item_id").unwrap_or_default() {
        programs::NEW => {
            let read = objectives::read(visit.engine(), visit.member.clone());
            let known = read_answer::<Items>(read).await;
            let places = known.iter().flat_map(|known| &known.items);
            let last = places.map(|item| item.sort_order).max().unwrap_or(0);
            body.insert("sortOrder".to_string(), json!(last + 1));
        }
        id => {
            body.insert("id".to_string(), json!(id));
        }
    }
    let own = Own(visit.member.clone());
    let body = JsonBody(Value::Object(body));
    let saved = written(objectives::write(visit.engine(), own, body)).await;
    answer(&engine, &visit, request, PROGRAMS, saved, None).await
}

/// `POST /tutoring/programs/objectives/{item_id}/delete`.
pub async fn remove_objective(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("item_id").unwrap_or_default();
    let removed = written(async {
        let own = Own(visit.member.clone());
        objectives::remove(visit.engine(), own, path_with("item_id", id)?).await
    })
    .await;
    answer(&engine, &visit, request, PROGRAMS, removed, None).await
}

/// `POST /tutoring/{view}/objectives/{item_id}`: where the newcomer is with it.
pub async fn note_objective(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = tutoring_in(&request);
    let form = request.form::<ObjectiveProgress>(ObjectiveProgress::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &address_of(&visit, &id)).await);
        }
    };
    let objective = request.get_path("item_id").unwrap_or_default();
    let path = format!(
        "{}/objectives/{}",
        at_bot(&id),
        urlencoding::encode(objective)
    );
    let noted = visit.send_to_bot(Method::PUT, &path, &form.body()).await;
    answer(&engine, &visit, request, &id, noted.map_err(from_bot), None).await
}

/// `POST /tutoring/{view}/missions-list`: opens the list of the missions.
pub async fn open_missions(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = tutoring_in(&request);
    let opened = written(async {
        let own = Own(visit.member.clone());
        tutoring_changes::open_missions(visit.engine(), own, path_with("period_id", &id)?).await
    })
    .await;
    answer(&engine, &visit, request, &id, opened, None).await
}

/// `POST /tutoring/{view}/missions`: a card of the list, given to the newcomer: it is
/// in their planning too.
pub async fn add_mission(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = tutoring_in(&request);
    let here = address_of(&visit, &id);
    let form = request.form::<NewMission>(NewMission::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let tutoring = period::read(&visit, &id).await;
    let Some(PeriodAnswer {
        period: tutoring, ..
    }) = tutoring
    else {
        let failure = Failure::refused(StatusCode::NOT_FOUND, &text("tu_not_found_title"));
        return Ok(refused(&request, failure, &here).await);
    };
    let Some(missions) = tutoring.missions else {
        let failure = Failure::refused(StatusCode::NOT_FOUND, &text("tu_missions_none"));
        return Ok(refused(&request, failure, &here).await);
    };
    let list = missions.list.id.as_str();
    let added = written(async {
        let own = Own(visit.member.clone());
        let path = path_with("list_id", list)?;
        cards::add(visit.engine(), own, path, JsonBody(form.body())).await
    })
    .await;
    let given = match added {
        Ok(added) => {
            let named = json!({ "list_id": list, "item_id": added["item"]["id"] });
            let to = json!({ "assigneeId": tutoring.summary.apprentice.id });
            written(async {
                let own = Own(visit.member.clone());
                cards::change(visit.engine(), own, path_of(named)?, JsonBody(to)).await
            })
            .await
        }
        refusal => refusal,
    };
    answer(&engine, &visit, request, &id, given, None).await
}

/// `POST /tutoring/{view}/logs`: a line of the logbook.
pub async fn add_log(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = tutoring_in(&request);
    let form = request.form::<LogbookEntry>(LogbookEntry::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &address_of(&visit, &id)).await);
        }
    };
    let added = written(async {
        let own = Own(visit.member.clone());
        let path = path_with("period_id", &id)?;
        tutoring_changes::add_log(visit.engine(), own, path, JsonBody(form.body())).await
    })
    .await;
    answer(&engine, &visit, request, &id, added, None).await
}

/// `POST /tutoring/{view}/reports`: what the tutor says of the newcomer.
pub async fn add_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = tutoring_in(&request);
    let form = request.form::<TutorReport>(TutorReport::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &address_of(&visit, &id)).await);
        }
    };
    let path = format!("{}/reports", at_bot(&id));
    let added = visit.send_to_bot(Method::POST, &path, &form.body()).await;
    let said = Some("tu_report_saved");
    answer(&engine, &visit, request, &id, added.map_err(from_bot), said).await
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
    let changed = written(async {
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
    let removed = written(async {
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
        Some(said) => saying(part, &said),
        None => saved(part),
    })
}
