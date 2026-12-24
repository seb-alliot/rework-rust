//! What is written from the staff's page, and from the tab of the staff in the file of
//! a member. The bot does what Discord has to hear of; the rest is written here. Each
//! route checks by itself who may write.
use chrono::{DateTime, Utc};
use runique::{
    error,
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    success,
};

use super::{
    Asked, CONTENT, NAME, PATH, Tab, answer::Members, chart::Schema, moves,
    organisation::Organisation, page_of, polls, roles_forms::Imported,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::{
        shared::page_form::PageForm,
        staff::{
            ChartDrawing, DisciplineSettings, DrawnPole, GradeDetails, ImportedGrade, LevelDetails,
            ListPanel, MemberGrade, MemberLevels, MemberPole, NewBlacklisted, NewPoll,
            NewStaffMember, NewWarning, PoleDetails, StaffMove, StaffPlaces, named_with,
        },
    },
    guild::{
        access::Own,
        staff::{
            blacklist, clearance_levels, clearances, grade_changes, list_panels, members,
            organisation_chart, organisation_schema, polls as poll_routes, separators, settings,
            warnings,
        },
    },
    pages::dashboard::{
        moderation::member_case::OpenedCase,
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, leaving_for, moved_to, refused, saying, saying_failed,
            },
            member_visit::{OwnVisit, Visit, render_page},
            opened_page::OpenedPage,
            page_links::query_of,
            route_answers::{path_with, read_answer},
            translated_texts::{text, text_with},
        },
        staff::{
            answers::{by_bot, encoded, from_bot, named, sent_fields, sent_with, written},
            planning::clock::{Clock, read_day, read_field},
        },
    },
};

/// The color of a pole made from the drawing.
const DRAWN_COLOR: &str = "#6366f1";

/// What a write leaves on the page.
struct Done {
    said: Said,
    then: Then,
    imported: Option<Imported>,
}

enum Said {
    /// The page shows it.
    Nothing,
    Done(String),
    /// A part of it was refused, and why.
    Failed(String),
}

enum Then {
    /// The dialog that the address opened closes.
    Closes,
    /// It stays open.
    Stays,
    /// The page is drawn with this address.
    Asks(String),
}

impl Done {
    fn quietly() -> Self {
        Self {
            said: Said::Nothing,
            then: Then::Closes,
            imported: None,
        }
    }

    fn saying(said: String) -> Self {
        Self {
            said: Said::Done(said),
            ..Self::quietly()
        }
    }

    fn failing(said: String) -> Self {
        Self {
            said: Said::Failed(said),
            ..Self::quietly()
        }
    }

    fn stays(self) -> Self {
        Self {
            then: Then::Stays,
            ..self
        }
    }
}

fn why(failure: &Failure) -> String {
    let said = match failure {
        Failure::Refused(_, said) => said.get("error").and_then(Value::as_str),
        _ => None,
    };
    said.map_or_else(|| text("save_failed"), str::to_owned)
}

fn words<'a>(body: &'a Map<String, Value>, name: &str) -> &'a str {
    body.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// How the page names a member of the staff.
async fn name_of(visit: &Visit, user_id: &str) -> String {
    let staff = read_answer::<Members>(members::read(visit.engine(), visit.member.clone())).await;
    let members = staff.map(|answer| answer.members).unwrap_or_default();
    let member = members.iter().find(|member| member.user_id == user_id);
    member.map_or_else(|| user_id.to_owned(), |member| member.name())
}

async fn clock_of(engine: &AEngine, visit: &Visit) -> Result<Clock, Failure> {
    Ok(Clock {
        zone: visit.timezone(engine).await?,
        now: Utc::now(),
    })
}

fn instant(at: DateTime<Utc>) -> Value {
    json!(at.to_rfc3339())
}

/// The page as it is after what was done, or why it wasn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Done, Failure>,
) -> Result<Response, Failure> {
    let case = OpenedCase::of(visit, &request);
    let opened = OpenedPage::of(visit, &request, PATH);
    let done = match done {
        Ok(done) => done,
        Err(failure) => {
            let back = case.map_or_else(|| opened.address(), |case| case.address());
            return Ok(refused(&request, failure, &back).await);
        }
    };
    let part = if let Some(case) = case {
        if is_from_htmx(&request.headers) {
            case.drawn(engine, visit, request).await?
        } else {
            return Ok(opened_again(&request, &case.address(), done.said).await);
        }
    } else {
        let mut asked: Asked = opened.asked();
        let query = match done.then {
            Then::Stays => None,
            Then::Closes => Some(asked.filters()),
            Then::Asks(query) => Some(query),
        };
        let opened = match &query {
            Some(query) => opened.asking(query.trim_start_matches('?')),
            None => opened,
        };
        let address = opened.address();
        if !is_from_htmx(&request.headers) {
            return Ok(opened_again(&request, &address, done.said).await);
        }
        asked = opened.asked();
        asked.imported = done.imported;
        let tab = Tab::named(&opened.tab).unwrap_or(Tab::Members);
        let Some((_, page)) = page_of(engine, visit, tab, &asked).await? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        moved_to(render_page(request, CONTENT, None, NAME, &page), &address)
    };
    Ok(match done.said {
        Said::Nothing => part,
        Said::Done(said) => saying(part, &said),
        Said::Failed(said) => saying_failed(part, &said),
    })
}

/// Sent without htmx: the page that opens says it.
async fn opened_again(request: &Page, address: &str, said: Said) -> Response {
    match said {
        Said::Nothing => {}
        Said::Done(said) => {
            success!(request.notices => said);
        }
        Said::Failed(said) => {
            error!(request.notices => said);
        }
    }
    leaving_for(request, address)
}

/// The same for what the page already shows: it stays as it is.
async fn answer_nothing(visit: &Visit, request: &Page, done: Result<(), Failure>) -> Response {
    let address = OpenedPage::of(visit, request, PATH).address();
    match done {
        Ok(()) if is_from_htmx(&request.headers) => StatusCode::NO_CONTENT.into_response(),
        Ok(()) => leaving_for(request, &address),
        Err(failure) => refused(request, failure, &address).await,
    }
}

// The warnings, the blacklist and what they lead to.

/// `POST /staff-management/new/warning`.
pub async fn add_warning(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_with::<NewWarning>(&request).await?;
        let clock = clock_of(&engine, &visit).await?;
        let end = read_field(words(&body, "expiresAt"));
        let end = end.map_or(Value::Null, |end| instant(clock.instant(end)));
        body.insert("expiresAt".into(), end);
        by_bot(&visit, Method::POST, "/staff/warnings", body).await?;
        Ok(Done::saying(text("sx_toast_warning_issued")).stays())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/warnings/{warning_id}/delete`.
pub async fn remove_warning(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "warning_id");
    let removed = written(async {
        let warning = path_with("warning_id", &id)?;
        warnings::remove(visit.engine(), visit.member.clone(), warning).await
    })
    .await;
    let done = removed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/new/blacklisted`.
pub async fn add_blacklisted(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_with::<NewBlacklisted>(&request).await?;
        let clock = clock_of(&engine, &visit).await?;
        let end = read_day(words(&body, "endDate"));
        let end = end.map_or(Value::Null, |end| instant(clock.midnight(end)));
        body.insert("endDate".into(), end);
        by_bot(&visit, Method::POST, "/staff/blacklist", body).await?;
        Ok(Done::quietly())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/blacklist/{user_id}/lift`.
pub async fn lift_blacklisted(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "user_id");
    let lifted = written(async {
        let account = path_with("user_id", &id)?;
        blacklist::remove(visit.engine(), visit.member.clone(), account).await
    })
    .await;
    let done = lifted.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/discipline`: its dialog stays open.
pub async fn change_discipline(visit: Visit, request: Page) -> Response {
    let changed = change_settings::<DisciplineSettings>(&visit, &request).await;
    answer_nothing(&visit, &request, changed).await
}

/// `POST /staff-management/places`: the roles and the channels of the staff.
pub async fn change_places(visit: Visit, request: Page) -> Response {
    let changed = change_settings::<StaffPlaces>(&visit, &request).await;
    answer_nothing(&visit, &request, changed).await
}

async fn change_settings<F: PageForm>(visit: &Visit, request: &Page) -> Result<(), Failure> {
    let (_, body) = sent_with::<F>(request).await?;
    let body = JsonBody(Value::Object(body));
    written(async { settings::change(visit.engine(), visit.member.clone(), body).await })
        .await
        .map(|_| ())
}

// The polls.

/// `POST /staff-management/new/poll`: the open ones are then shown.
pub async fn add_poll(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_with::<NewPoll>(&request).await?;
        if let Some(end) = read_field(words(&body, "closesAt")) {
            let clock = clock_of(&engine, &visit).await?;
            body.insert("closesAt".into(), instant(clock.instant(end)));
        }
        by_bot(&visit, Method::POST, "/staff/polls", body).await?;
        Ok(Done {
            then: Then::Asks(polls::OPEN_ONES.to_owned()),
            ..Done::quietly()
        })
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/polls/{poll_id}/close`.
pub async fn close_poll(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "poll_id");
    let closed = written(async {
        let poll = path_with("poll_id", &id)?;
        poll_routes::close(visit.engine(), visit.member.clone(), poll).await
    })
    .await;
    let done = closed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/polls/{poll_id}/vote/{option_id}`.
pub async fn vote(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = json!({
        "pollId": named(&request, "poll_id"),
        "optionId": named(&request, "option_id"),
    });
    let cast = written(async {
        let member = Own(visit.member.clone());
        poll_routes::cast_vote(visit.engine(), member, JsonBody(body)).await
    })
    .await;
    let done = cast.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

// The members.

/// `POST /staff-management/new/member`: with their grades in the other poles, given
/// one after the other.
pub async fn add_member(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_with::<NewStaffMember>(&request).await?;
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
                return Ok(Done::failing(why(&from_bot(refusal))));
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
        let (_, body) = sent_with::<MemberGrade>(&request).await?;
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
    let switched = written(async {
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
        let (_, body) = sent_with::<MemberPole>(&request).await?;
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
        let (_, mut body) = sent_with::<MemberLevels>(&request).await?;
        let poles = named_with(&sent_fields(&request), "poleClearances.");
        body.insert("poleClearances".into(), Value::Object(poles));
        let id = named(&request, "user_id");
        written(async {
            let account = path_with("staff_user_id", &id)?;
            let body = JsonBody(Value::Object(body));
            clearances::change(visit.engine(), visit.member.clone(), account, body).await
        })
        .await?;
        Ok(Done::saying(text("toast_clearances_saved")).stays())
    }
    .await;
    answer(&engine, &visit, request, done).await
}

// The grades and the poles.

/// `POST /staff-management/new/grade`.
pub async fn add_grade(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_with::<GradeDetails>(&request).await?;
        // The color comes later, from its edit.
        body.retain(|_, value| !value.is_null());
        body.remove("color");
        let body = JsonBody(Value::Object(body));
        written(async { grade_changes::add(visit.engine(), visit.member.clone(), body).await })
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
        let (_, body) = sent_with::<GradeDetails>(&request).await?;
        let id = named(&request, "role_id");
        written(async {
            let grade = path_with("role_id", &id)?;
            let body = JsonBody(Value::Object(body));
            grade_changes::change(visit.engine(), visit.member.clone(), grade, body).await
        })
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
    let removed = written(async {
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
    let (form, mut body) = sent_with::<PoleDetails>(request).await?;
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
        let (_, body) = sent_with::<ImportedGrade>(&request).await?;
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
    let applied = written(async { separators::apply(visit.engine(), member).await }).await;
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
        let (_, body) = sent_with::<LevelDetails>(&request).await?;
        let body = JsonBody(Value::Object(body));
        written(async { clearance_levels::add(visit.engine(), visit.member.clone(), body).await })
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
        let (_, body) = sent_with::<LevelDetails>(&request).await?;
        let id = named(&request, "level_id");
        written(async {
            let level = path_with("level_id", &id)?;
            let body = JsonBody(Value::Object(body));
            clearance_levels::change(visit.engine(), visit.member.clone(), level, body).await
        })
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
    let removed = written(async {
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
    let (_, body) = sent_with::<ListPanel>(request).await?;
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
    let removed = written(async {
        let panel = path_with("panel_id", &id)?;
        list_panels::remove(visit.engine(), visit.member.clone(), panel).await
    })
    .await;
    let done = removed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

// What is dragged. A refusal draws the page again: a part may have moved.

/// `POST /staff-management/grades/{role_id}/move`.
pub async fn move_grade(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, body) = sent_with::<StaffMove>(&request).await?;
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
        let (_, body) = sent_with::<StaffMove>(&request).await?;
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
        let (_, body) = sent_with::<StaffMove>(&request).await?;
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
            Err(failure) => Done::failing(why(&failure)),
        })
    }
    .await;
    answer(&engine, &visit, request, done).await
}

// The free drawing of the chart.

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
    let (_, body) = sent_with::<ChartDrawing>(request).await?;
    let body = JsonBody(Value::Object(body));
    let member = visit.member.clone();
    let saved = written(async { organisation_chart::write(visit.engine(), member, body).await });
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
        let (_, mut body) = sent_with::<DrawnPole>(&request).await?;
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
