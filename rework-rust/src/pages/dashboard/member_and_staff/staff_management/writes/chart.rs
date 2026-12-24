//! What is moved or drawn on the chart.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Done, answer, answer_nothing, failure_text, name_of, words};
use crate::staff_management::{
    PATH, Tab,
    chart_views::chart::Schema,
    grades_and_poles::{moves, organisation::Organisation},
};
use base::common::web::{request::JsonBody, response::Failure};
use guild_staff::{
    formulaires::{ChartDrawing, DrawnPole, StaffMove},
    organisation::{organisation_chart, organisation_schema},
};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::read_answer,
        page::{
            member_visit::{OwnVisit, Visit},
            opened_page::OpenedPage,
        },
        writing::translated_texts::{text, text_with},
    },
    staff::answers::{answer_of_write, by_bot, named, sent_form_and_values},
};

/// The color of a pole made from the drawing.
const DRAWN_COLOR: &str = "#6366f1";

/// `POST /staff-management/grades/{role_id}/move`.
pub async fn move_grade(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<StaffMove>(&request).await?;
        let organisation = Organisation::ask(&visit).await;
        let id = named(&request, "role_id");
        let asked = |name| body.get(name).and_then(Value::as_str);
        let (before, pole) = (asked("before"), asked("pole"));
        let moved = moves::move_grade(&visit, &organisation, &id, before, pole).await;
        Ok(match moved {
            Ok(()) => Done::quietly(),
            // Each tab has its own words for it.
            Err(_) if OpenedPage::of(&visit, &request, PATH).tab == Tab::Grades.name() => {
                Done::failing(text("sm_err_role_order_update"))
            }
            Err(_) => Done::failing(text("sm_err_reorder")),
        })
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/poles/{pole_id}/move`.
pub async fn move_pole(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<StaffMove>(&request).await?;
        let schema = organisation_schema::read(visit.engine(), visit.member.clone());
        let Some(schema) = read_answer::<Schema>(schema).await else {
            return Ok(Done::failing(text("sm_err_reorder")));
        };
        let id = named(&request, "pole_id");
        let asked = |name| body.get(name).and_then(Value::as_str);
        let (parent, before) = (asked("pole"), asked("before"));
        let moved = moves::move_pole(&visit, &schema, &id, parent, before).await;
        Ok(match moved {
            Ok(()) => Done::quietly(),
            Err(_) => Done::failing(text("sm_err_reorder")),
        })
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/members/{user_id}/move`: to another grade of the chart.
pub async fn move_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<StaffMove>(&request).await?;
        let id = named(&request, "user_id");
        let grade = words(&body, "grade");
        let (from, pole) = (words(&body, "from"), words(&body, "pole"));
        let moved = moves::move_member(&visit, &id, from, pole, grade).await;
        Ok(match moved {
            Ok(()) => {
                let name = name_of(&visit, &id).await;
                let named = [("name", name.as_str()), ("grade", grade)];
                Done::saying(text_with("sm_org_toast_moved", &named))
            }
            Err(failure) => Done::failing(failure_text(&failure)),
        })
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/canvas`: its script shows it already.
pub async fn write_canvas(visit: Visit, request: Page) -> Response {
    let saved = save_canvas(&visit, &request).await;
    answer_nothing(&visit, &request, saved).await
}

/// `POST /staff-management/canvas/frames`: the drawing with a frame more, which the
/// server draws.
pub async fn add_frame(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done = save_canvas(&visit, &request).await;
    let done = done.map(|()| Done::quietly());
    answer(&engine, &visit, request, done).await
}

async fn save_canvas(visit: &Visit, request: &Page) -> Result<(), Failure> {
    let (_, body) = sent_form_and_values::<ChartDrawing>(request).await?;
    let body = JsonBody(Value::Object(body));
    let member = visit.member.clone();
    let saved = answer_of_write(async {
        organisation_chart::save_chart(visit.engine(), member, body).await
    });
    saved.await.map(|_| ()).map_err(|_| {
        let why = text("sm_canvas_save_error");
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    })
}

/// `POST /staff-management/canvas/poles`: a pole made from the drawing.
pub async fn add_drawn_pole(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_form_and_values::<DrawnPole>(&request).await?;
        body.insert("color".into(), json!(DRAWN_COLOR));
        for unset in ["description", "icon", "discordRoleId", "responsableUserId"] {
            body.insert(unset.into(), Value::Null);
        }
        by_bot(&visit, Method::POST, "/staff/hierarchies", body).await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}
