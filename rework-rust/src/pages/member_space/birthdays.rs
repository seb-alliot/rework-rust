//! The birthdays of the member, one a server.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    member::{Member, answer, failed, nothing},
    texts::TEXTS,
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    economy::page_writes::{answer_of_write, sent_form_values},
    visit::member_visit::render_page,
};
use forms_user::BirthdayDate;
use guild_core::user::birthdays;
use tools::{
    answers::route_answers::{path_with, read_long_answer},
    forms::htmx_forms::check_token,
    writing::{
        clock::month_names,
        kept_texts::kept_texts,
        translated_texts::{Texts, text_with},
    },
};

const TEMPLATE: &str = "pages/member_space/_birthdays.html";

/// `GET /api/user/me/birthdays`
#[derive(Deserialize)]
struct Saved {
    guilds: Vec<OfServer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfServer {
    guild_id: String,
    guild_name: String,
    birthday: Option<Date>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Date {
    day: usize,
    month: usize,
    show_in_calendar: bool,
}

#[derive(Serialize)]
struct Birthday {
    guild_id: String,
    guild_name: String,
    /// 0 for the day and the month of who gave none.
    day: usize,
    month: usize,
    is_shown: bool,
    has_date: bool,
    day_label: String,
    month_label: String,
}

#[derive(Serialize)]
struct Shown {
    birthdays: Vec<Birthday>,
    months: &'static [&'static str; 12],
    text: &'static Texts,
}

/// `GET /me/birthdays`
pub async fn show(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let Some(saved) = saved_dates(engine, &member).await else {
        return nothing();
    };
    if saved.guilds.is_empty() {
        return nothing();
    }
    drawn(request, saved)
}

async fn saved_dates(engine: AEngine, member: &Member) -> Option<Saved> {
    read_long_answer(birthdays::read(Extension(engine), member.signed_in())).await
}

/// `POST /me/birthdays/{guild_id}/save`: the page takes the line of the server from the
/// answer.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let written = async {
        let sent = sent_form_values::<BirthdayDate>(&request).await?;
        let server = path_with("guild_id", request.get_path("guild_id").unwrap_or_default())?;
        answer_of_write(birthdays::save(
            Extension(engine.clone()),
            member.signed_in(),
            server,
            JsonBody(sent),
        ))
        .await
    };
    let written = written.await.map(|_| ());
    written_then_drawn(engine, member, request, written, "me_saved").await
}

/// `POST /me/birthdays/{guild_id}/remove`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let written = async {
        check_token(&request)?;
        let server = path_with("guild_id", request.get_path("guild_id").unwrap_or_default())?;
        let removed = birthdays::remove(Extension(engine.clone()), member.signed_in(), server);
        let removed = answer_of_write(removed).await;
        removed.map_err(|_| failed(StatusCode::BAD_REQUEST, "me_save_error"))
    };
    let written = written.await.map(|_| ());
    written_then_drawn(engine, member, request, written, "me_bday_removed").await
}

async fn written_then_drawn(
    engine: AEngine,
    member: Member,
    request: Page,
    written: Result<(), Failure>,
    said: &str,
) -> Response {
    let written = match written {
        Ok(()) => {
            let saved = saved_dates(engine, &member).await;
            saved.ok_or_else(|| failed(StatusCode::BAD_GATEWAY, "common_error"))
        }
        Err(failure) => Err(failure),
    };
    answer(request, written, said, drawn).await
}

fn drawn(request: Page, saved: Saved) -> Response {
    let birthdays = saved.guilds.into_iter().map(|of| {
        let date = of.birthday.as_ref();
        let named = |name: &str| text_with(name, &[("server", &of.guild_name)]);
        Birthday {
            day_label: named("me_bday_day"),
            month_label: named("me_bday_month"),
            guild_id: of.guild_id,
            guild_name: of.guild_name,
            day: date.map_or(0, |date| date.day),
            month: date.map_or(0, |date| date.month),
            is_shown: date.is_some_and(|date| date.show_in_calendar),
            has_date: date.is_some(),
        }
    });
    let shown = Shown {
        birthdays: birthdays.collect(),
        months: month_names(),
        text: kept_texts(TEXTS),
    };
    render_page(request, TEMPLATE, None, "shown", &shown)
}
