//! The missions, the logbook and the reports of a tutoring.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{address_of, answer, tutoring_in};
use crate::{answer::PeriodAnswer, period};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{staff::answers::answer_of_write, visit::member_visit::OwnVisit};
use guild_core::access::Own;
use guild_doing_lists::cards;
use guild_tutoring::{
    formulaires::{LogbookEntry, NewMission, TutorReport},
    tutoring_changes, tutoring_steps,
};
use tools::{
    answers::route_answers::{path_of, path_with},
    forms::htmx_forms::{check_action, refused, why_refused},
    writing::translated_texts::text,
};

/// `POST /tutoring/{view}/missions-list`: opens the list of the missions.
pub async fn open_missions(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = tutoring_in(&request);
    let opened = answer_of_write(async {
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
    let added = answer_of_write(async {
        let own = Own(visit.member.clone());
        let path = path_with("list_id", list)?;
        cards::add(visit.engine(), own, path, JsonBody(form.body())).await
    })
    .await;
    let given = match added {
        Ok(added) => {
            let named = json!({ "list_id": list, "item_id": added["item"]["id"] });
            let to = json!({ "assigneeId": tutoring.summary.apprentice.id });
            answer_of_write(async {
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
    let added = answer_of_write(async {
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
    let body = JsonBody(form.body());
    let added = answer_of_write(async {
        let own = Own(visit.member.clone());
        tutoring_steps::add_report(visit.engine(), own, path_with("period_id", &id)?, body).await
    })
    .await;
    let said = Some("tu_report_saved");
    answer(&engine, &visit, request, &id, added, said).await
}
