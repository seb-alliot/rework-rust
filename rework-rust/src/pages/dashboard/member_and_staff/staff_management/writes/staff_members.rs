//! The members of the staff.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, json},
        *,
    },
};

use super::{Done, answer, failure_text, name_of, words};
use base::common::web::response::Failure;
use guild_staff::{
    formulaires::{MemberClearances, MemberGrade, MemberPole, NewStaffMember, named_with},
    team::{clearances, members},
};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::check_action,
        page::member_visit::{OwnVisit, Visit},
        writing::translated_texts::{text, text_with},
    },
    staff::answers::{
        answer_of_write, by_bot, encoded, from_bot, named, sent_fields, sent_form_and_values,
    },
};

/// `POST /staff-management/new/member`: with their grades in the other poles, given
/// one after the other.
pub async fn add_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<NewStaffMember>(&request).await?;
        let id = words(&body, "userId").to_owned();
        let name = match words(&body, "username") {
            "" => id.clone(),
            name => name.to_owned(),
        };
        by_bot(&visit, Method::POST, "/staff/members", body).await?;
        let path = format!(
            "/staff/members/{}/hierarchy-grade",
            urlencoding::encode(&id)
        );
        for (pole, grade) in named_with(&sent_fields(&request), "pole-") {
            let held = json!({ "hierarchyId": pole, "grade": grade });
            let given = visit.send_to_bot(Method::POST, &path, &held).await;
            if let Err(refusal) = given {
                // They are in the staff all the same: the page shows it.
                return Ok(Done::failing(failure_text(&from_bot(refusal))));
            }
        }
        let said = text_with("sx_toast_member_added", &[("name", &name)]);
        Ok(Done::saying(said))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/members/{user_id}/grade/{way}`: to the grade above, `up`, or
/// the one under.
pub async fn shift_grade(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<MemberGrade>(&request).await?;
        let grade = words(&body, "grade").to_owned();
        let path = format!("/staff/members/{}", encoded(&request, "user_id"));
        by_bot(&visit, Method::PATCH, &path, body).await?;
        let name = name_of(&visit, &named(&request, "user_id")).await;
        let said = if named(&request, "way") == "up" {
            "sx_toast_promoted"
        } else {
            "sx_toast_demoted"
        };
        let said = text_with(said, &[("name", &name), ("grade", &grade)]);
        Ok(Done::saying(said).stays())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/members/{user_id}/tutor`.
pub async fn switch_tutor(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "user_id");
    let switched = answer_of_write(async {
        let account = path_with("user_id", &id)?;
        members::switch_tutor(visit.engine(), visit.member.clone(), account).await
    })
    .await;
    let done = switched.map(|_| Done::quietly().stays());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/members/{user_id}/status/{status}`: `suspend`, `unsuspend`,
/// or `remove`, which closes their file.
pub async fn change_status(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let status = named(&request, "status");
    if !["suspend", "unsuspend", "remove"].contains(&status.as_str()) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let path = format!("/staff/members/{}", encoded(&request, "user_id"));
    let body = json!({ "action": status });
    let changed = visit.send_to_bot(Method::PATCH, &path, &body).await;
    let done = changed.map_err(from_bot).map(|_| {
        if status == "remove" {
            Done::quietly()
        } else {
            Done::quietly().stays()
        }
    });
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/members/{user_id}/poles`: a grade in a pole.
pub async fn add_member_pole(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<MemberPole>(&request).await?;
        let id = encoded(&request, "user_id");
        let path = format!("/staff/members/{id}/hierarchy-grade");
        by_bot(&visit, Method::POST, &path, body).await?;
        Ok(Done::quietly().stays())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/members/{user_id}/poles/{pole_id}/delete`.
pub async fn remove_member_pole(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = encoded(&request, "user_id");
    let pole = encoded(&request, "pole_id");
    let path = format!("/staff/members/{id}/hierarchy-grade/{pole}");
    let removed = by_bot(&visit, Method::DELETE, &path, Map::new()).await;
    let done = removed.map(|_| Done::quietly().stays());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/members/{user_id}/levels`: their clearances.
pub async fn change_member_levels(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let form = request.form::<MemberClearances>(MemberClearances::NAME);
        let id = named(&request, "user_id");
        let member = &visit.member;
        answer_of_write(clearances::change_sent(
            &engine, member, &id, form, &request,
        ))
        .await?;
        Ok(Done::saying(text("toast_clearances_saved")).stays())
    }
    .await;
    answer(&engine, &visit, request, done).await
}
