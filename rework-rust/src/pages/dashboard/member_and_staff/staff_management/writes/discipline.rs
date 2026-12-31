//! The warnings, the blacklist and their settings.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{Done, answer, answer_nothing, clock_of, instant, words};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::day_of;
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_form_and_values},
    visit::member_visit::Visit,
};
use guild_staff::{
    discipline::{blacklist, new_measures, warnings},
    formulaires::{DisciplineSettings, NewBlacklisted, NewWarning, StaffPlaces},
    settings,
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::check_action,
    writing::{clock::read_field, translated_texts::text},
};

/// `POST /staff-management/new/warning`.
pub async fn add_warning(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_form_and_values::<NewWarning>(&request).await?;
        let clock = clock_of(&engine, &visit).await?;
        let end = read_field(words(&body, "expiresAt"));
        let end = end.map_or(Value::Null, |end| instant(clock.instant(end)));
        body.insert("expiresAt".into(), end);
        let body = JsonBody(Value::Object(body));
        answer_of_write(new_measures::add_warning(
            visit.engine(),
            visit.member.clone(),
            body,
        ))
        .await?;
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
    let removed = answer_of_write(async {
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
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_form_and_values::<NewBlacklisted>(&request).await?;
        let clock = clock_of(&engine, &visit).await?;
        let end = day_of(words(&body, "endDate"));
        let end = end.map_or(Value::Null, |end| instant(clock.midnight(end)));
        body.insert("endDate".into(), end);
        let body = JsonBody(Value::Object(body));
        answer_of_write(new_measures::add_to_blacklist(
            visit.engine(),
            visit.member.clone(),
            body,
        ))
        .await?;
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
    let lifted = answer_of_write(async {
        let account = path_with("user_id", &id)?;
        blacklist::remove(visit.engine(), visit.member.clone(), account).await
    })
    .await;
    let done = lifted.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/discipline`: its dialog stays open.
pub async fn change_discipline(visit: Visit, request: Page) -> Response {
    let form = request.form::<DisciplineSettings>(DisciplineSettings::NAME);
    let engine = visit.engine().0;
    let changed = settings::change_discipline_sent(&engine, &visit.member, form, &request);
    let changed = answer_of_write(changed).await.map(|_| ());
    answer_nothing(&visit, &request, changed).await
}

/// `POST /staff-management/places`: the roles and the channels of the staff.
pub async fn change_places(visit: Visit, request: Page) -> Response {
    let form = request.form::<StaffPlaces>(StaffPlaces::NAME);
    let engine = visit.engine().0;
    let changed = settings::change_places_sent(&engine, &visit.member, form, &request);
    let changed = answer_of_write(changed).await.map(|_| ());
    answer_nothing(&visit, &request, changed).await
}
