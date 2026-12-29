//! The objectives of the path, and those noted in a tutoring.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{address_of, answer, tutoring_in};
use crate::{PROGRAMS, answer::Items, programs};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{staff::answers::answer_of_write, visit::member_visit::OwnVisit};
use guild_core::access::Own;
use guild_tutoring::{
    formulaires::{Objective, ObjectiveProgress},
    objectives, tutoring_steps,
};
use tools::{
    answers::route_answers::{path_of, path_with, read_answer},
    forms::htmx_forms::{check_action, refused, why_refused},
};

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
    let saved = answer_of_write(objectives::save_objective(visit.engine(), own, body)).await;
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
    let removed = answer_of_write(async {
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
    let step = json!({ "period_id": id, "item_id": objective });
    let body = JsonBody(form.body());
    let noted = answer_of_write(async {
        let own = Own(visit.member.clone());
        tutoring_steps::note_objective(visit.engine(), own, path_of(step)?, body).await
    })
    .await;
    answer(&engine, &visit, request, &id, noted, None).await
}
