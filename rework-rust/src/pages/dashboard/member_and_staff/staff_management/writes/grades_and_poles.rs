//! The grades, the poles, the clearance levels and the panels.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Map, *},
};

use super::{Done, Said, Then, answer};
use crate::staff_management::grades_and_poles::roles_forms::Imported;
use base::common::web::response::Failure;
use form_shared::sent_columns::checked;
use guild_staff::{
    formulaires::{ClearanceLevel, ImportedRole, ListPanel, PoleDetails, StaffGrade},
    organisation::{grade_changes, list_panels, separators},
    team::clearance_levels,
};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::check_action,
        page::{
            member_visit::{OwnVisit, Visit},
            page_links::query_of,
        },
        writing::translated_texts::text,
    },
    staff::answers::{answer_of_write, by_bot, encoded, named, sent_form_and_values},
};

/// `POST /staff-management/new/grade`.
pub async fn add_grade(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<StaffGrade>(StaffGrade::NAME);
        answer_of_write(grade_changes::add_sent(
            &engine,
            &visit.member,
            form,
            &request,
        ))
        .await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/grades/{role_id}`.
pub async fn change_grade(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<StaffGrade>(StaffGrade::NAME);
        let id = named(&request, "role_id");
        let member = &visit.member;
        answer_of_write(grade_changes::change_sent(
            &engine, member, id, form, &request,
        ))
        .await?;
        Ok(Done::saying(text("sm_toast_role_updated")))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/grades/{role_id}/delete`.
pub async fn remove_grade(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "role_id");
    let removed = answer_of_write(async {
        let grade = path_with("role_id", &id)?;
        grade_changes::remove(visit.engine(), visit.member.clone(), grade).await
    })
    .await;
    let done = removed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/new/pole`.
pub async fn add_pole(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done = write_pole(&visit, &request, Method::POST, "/staff/hierarchies").await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/poles/{pole_id}`.
pub async fn change_pole(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("/staff/hierarchies/{}", encoded(&request, "pole_id"));
    let done = write_pole(&visit, &request, Method::PATCH, &path).await;
    answer(&engine, &visit, request, done).await
}

async fn write_pole(
    visit: &Visit,
    request: &Page,
    method: Method,
    path: &str,
) -> Result<Done, Failure> {
    let (form, mut body) = sent_form_and_values::<PoleDetails>(request).await?;
    form.completes(&mut body);
    by_bot(visit, method, path, body).await?;
    Ok(Done::quietly())
}

/// `POST /staff-management/poles/{pole_id}/delete`.
pub async fn remove_pole(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/staff/hierarchies/{}", encoded(&request, "pole_id"));
    let removed = by_bot(&visit, Method::DELETE, &path, Map::new()).await;
    let done = removed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/poles/{pole_id}/import`: its dialog says who was added.
pub async fn import_grade(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<ImportedRole>(ImportedRole::NAME);
        let body = checked(form, &request).await?.body();
        let id = encoded(&request, "pole_id");
        let path = format!("/staff/hierarchies/{id}/import-roles");
        let answer = by_bot(&visit, Method::POST, &path, body).await?;
        Ok(Done {
            imported: Some(Imported::of(&answer)),
            ..Done::quietly().stays()
        })
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/separators`: the poles without a separator get theirs.
pub async fn apply_separators(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let member = visit.member.clone();
    let applied = answer_of_write(async { separators::apply(visit.engine(), member).await }).await;
    let done = applied.map(|_| Done::saying(text("sx_sep_applied")));
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/new/level`: the list of the clearance levels stays open.
pub async fn add_level(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<ClearanceLevel>(ClearanceLevel::NAME);
        answer_of_write(clearance_levels::add_sent(
            &engine,
            &visit.member,
            form,
            &request,
        ))
        .await?;
        Ok(with_levels(Said::Done(text("sx_clr_saved"))))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/levels/{level_id}`.
pub async fn change_level(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<ClearanceLevel>(ClearanceLevel::NAME);
        let id = named(&request, "level_id");
        let member = &visit.member;
        answer_of_write(clearance_levels::change_sent(
            &engine, member, &id, form, &request,
        ))
        .await?;
        Ok(with_levels(Said::Done(text("sx_clr_saved"))))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/levels/{level_id}/delete`.
pub async fn remove_level(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "level_id");
    let removed = answer_of_write(async {
        let level = path_with("level_id", &id)?;
        clearance_levels::remove(visit.engine(), visit.member.clone(), level).await
    })
    .await;
    let done = removed.map(|_| with_levels(Said::Nothing));
    answer(&engine, &visit, request, done).await
}

/// The clearance levels stay open, on a new one.
fn with_levels(said: Said) -> Done {
    Done {
        said,
        then: Then::Asks(query_of(&[("levels", "all")])),
        imported: None,
    }
}

/// `POST /staff-management/new/panel`: a message that lists the staff.
pub async fn add_panel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done = write_panel(&visit, &request, Method::POST, "/staff/list-panels").await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/panels/{panel_id}`.
pub async fn change_panel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("/staff/list-panels/{}", encoded(&request, "panel_id"));
    let done = write_panel(&visit, &request, Method::PATCH, &path).await;
    answer(&engine, &visit, request, done).await
}

async fn write_panel(
    visit: &Visit,
    request: &Page,
    method: Method,
    path: &str,
) -> Result<Done, Failure> {
    let (_, body) = sent_form_and_values::<ListPanel>(request).await?;
    by_bot(visit, method, path, body).await?;
    Ok(Done::saying(text("slp_published")))
}

/// `POST /staff-management/panels/{panel_id}/delete`.
pub async fn remove_panel(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "panel_id");
    let removed = answer_of_write(async {
        let panel = path_with("panel_id", &id)?;
        list_panels::remove(visit.engine(), visit.member.clone(), panel).await
    })
    .await;
    let done = removed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}
