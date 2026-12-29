//! The members of the staff.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Done, answer, failure_text, name_of, words};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_fields, sent_form_and_values},
    visit::member_visit::Visit,
};
use guild_staff::{
    formulaires::{MemberClearances, MemberGrade, MemberPole, NewStaffMember, named_with},
    organisation::pole_changes::pole_members,
    team::{clearances, member_changes, members},
};
use tools::{
    answers::route_answers::{path_of, path_with},
    forms::htmx_forms::check_action,
    writing::translated_texts::{text, text_with},
};

/// `POST /staff-management/new/member`: with their grades in the other poles, given
/// one after the other.
pub async fn add_member(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<NewStaffMember>(&request).await?;
        let id = words(&body, "userId").to_owned();
        let name = match words(&body, "username") {
            "" => id.clone(),
            name => name.to_owned(),
        };
        let member = &visit.member;
        let body = JsonBody(Value::Object(body));
        answer_of_write(member_changes::add(visit.engine(), member.clone(), body)).await?;
        for (pole, grade) in named_with(&sent_fields(&request), "pole-") {
            let held = json!({ "hierarchyId": pole, "grade": grade });
            if let Err(refusal) = give_pole(&visit, &id, held).await {
                // They are in the staff all the same: the page shows it.
                return Ok(Done::failing(failure_text(&refusal)));
            }
        }
        let said = text_with("sx_toast_member_added", &[("name", &name)]);
        Ok(Done::saying(said))
    }
    .await;
    answer(&engine, &visit, request, done).await
}

async fn give_pole(visit: &Visit, user_id: &str, held: Value) -> Result<Value, Failure> {
    answer_of_write(async {
        let account = path_with("user_id", user_id)?;
        let member = visit.member.clone();
        pole_members::add(visit.engine(), member, account, JsonBody(held)).await
    })
    .await
}

async fn change(visit: &Visit, user_id: &str, body: Value) -> Result<Value, Failure> {
    answer_of_write(async {
        let account = path_with("user_id", user_id)?;
        let member = visit.member.clone();
        member_changes::change(visit.engine(), member, account, JsonBody(body)).await
    })
    .await
}

/// `POST /staff-management/members/{user_id}/grade/{way}`: to the grade above, `up`, or
/// the one under.
pub async fn shift_grade(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<MemberGrade>(&request).await?;
        let grade = words(&body, "grade").to_owned();
        let user_id = named(&request, "user_id");
        change(&visit, &user_id, Value::Object(body)).await?;
        let name = name_of(&visit, &user_id).await;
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
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let status = named(&request, "status");
    if !["suspend", "unsuspend", "remove"].contains(&status.as_str()) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let body = json!({ "action": status });
    let changed = change(&visit, &named(&request, "user_id"), body).await;
    let done = changed.map(|_| {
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
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_form_and_values::<MemberPole>(&request).await?;
        let user_id = named(&request, "user_id");
        give_pole(&visit, &user_id, Value::Object(body)).await?;
        Ok(Done::quietly().stays())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/members/{user_id}/poles/{pole_id}/delete`.
pub async fn remove_member_pole(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let removed = answer_of_write(async {
        let place = path_of(json!({
            "user_id": named(&request, "user_id"),
            "pole_id": named(&request, "pole_id"),
        }))?;
        pole_members::remove(visit.engine(), visit.member.clone(), place).await
    })
    .await;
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
