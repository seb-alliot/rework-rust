//! `/dashboard/{guild_id}/planning`: the staff's week, with its meetings, calls,
//! absences and tasks, over what the rest of the server has at a date. Hours are
//! the server's. The address holds what is shown (`address.rs`).
mod address;
mod answer;
mod content;
mod details;
mod forms;
mod items;
mod rights;
mod routes;
mod side;
mod team_times;
mod texts;
mod toolbar;
mod views;
mod writes;

use chrono::{NaiveDate, SecondsFormat, TimeDelta};
use runique::{
    axum::{extract::rejection::QueryRejection, http::Uri},
    http::request::Request as Page,
    prelude::*,
};

use address::{Address, Asked};
use answer::{Calendar, Grades, Staff};
use base_web::response::Failure;
use clock::Clock;
use content::{Content, content};
use dashboard_frame::{
    layout::page_frame::{self, Shell},
    visit::member_visit::{Visit, render_page},
};
use guild_absences as absences;
use guild_core::access::Own;
use guild_staff as staff;
use rights::Rights;
use tools::{
    answers::route_answers::{query_in, read_answer},
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};

pub use routes::routes;
use tools::writing::clock;
pub use writes::{
    add_absence, add_call, add_date_poll, add_meeting, add_pin, add_reminder, add_reminder_about,
    add_server_event, add_task, answer_meeting, change_approval, change_call_rights,
    change_meeting, change_task_field, close_date_poll, excuse_from_meeting, move_call,
    move_meeting, move_task, remove_absence, remove_call, remove_date_poll, remove_meeting,
    remove_pin, remove_reminder, remove_task, rename_call, rename_meeting, save_availability,
    set_absence_status, set_meeting_status, set_task_length, set_task_status, team_availability,
    undate_task, vote_on_date,
};

const TEMPLATE: &str = "pages/dashboard/staff/planning.html";

/// What the buttons and the forms change, for htmx.
const CONTENT: &str = "pages/dashboard/staff/_planning_content.html";

/// What a bubble shows.
const PART: &str = "pages/dashboard/staff/planning_part.html";

/// What the templates call the page.
const NAME: &str = "planning";

const PATH: &str = "/planning";

const MODULE: &str = "absences";

const MEETINGS: &str = "meetings";

const TASKS: &str = "tasks";

/// `who` for the whole staff.
const EVERYONE: &str = "all";

/// The absences to decide, among the layers of `hide`.
const REQUESTS: &str = "pending";

/// What isn't shown until the member asks for it.
const HIDDEN_AT_FIRST: &str = "voice";

/// How far the absences left to decide are looked for.
const REQUESTS_FROM: TimeDelta = TimeDelta::days(30);

const REQUESTS_TO: TimeDelta = TimeDelta::days(180);

/// What `pages/dashboard/staff/_planning_content.html` shows.
#[derive(Serialize)]
struct PlanningPage {
    is_off: bool,
    modules: String,
    /// The page once what is over it closes.
    here: String,
    /// The address the writes are under.
    writes: String,
    /// The server's API: the forms and the files read there.
    api: String,
    zone: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

/// What `answer` gives, only waited for when it is needed.
async fn answer_if_needed<T>(
    is_needed: bool,
    answer: impl Future<Output = Option<T>>,
) -> Option<T> {
    if is_needed { answer.await } else { None }
}

/// The calendar of `path`.
async fn calendar_at(visit: &Visit, path: &str) -> Option<Calendar> {
    read_answer(async {
        let member = Own(visit.member.clone());
        absences::read_calendar(visit.engine(), member, query_in(path)?).await
    })
    .await
}

pub async fn planning(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(mut asked) = asked.unwrap_or_default();
    asked.tab = request.get_path("tab").map(str::to_owned);
    let Some((shell, page)) = load(&engine, &visit, &asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(if asked.part.is_some() {
        render_page(request, PART, None, NAME, &page)
    } else if is_from_htmx(&request.headers) {
        render_page(request, CONTENT, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// What the address the browser is at asks for: a write is answered with it.
fn read_browser_address(headers: &HeaderMap) -> Asked {
    let address = headers
        .get("hx-current-url")
        .and_then(|address| address.to_str().ok())
        .and_then(|address| address.parse::<Uri>().ok());
    let Some(address) = address else {
        return Asked::default();
    };
    let mut asked = Query::<Asked>::try_from_uri(&address)
        .map(|Query(asked)| asked)
        .unwrap_or_default();
    let tab = address.path().split_once(PATH).map(|(_, tab)| tab);
    asked.tab = tab.and_then(|tab| tab.strip_prefix('/')).map(str::to_owned);
    asked
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
) -> Result<Option<(Shell, PlanningPage)>, Failure> {
    let (shell, staff, grades, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Staff>(staff::team::members::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Grades>(staff::organisation::roles::read(
            visit.engine(),
            visit.member.clone()
        )),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let clock = Clock {
        zone: zone?,
        now: Utc::now(),
    };
    let address = Address::of(link_to(visit.guild_id(), PATH), asked, clock.today());
    let is_off = state.is_off(MODULE);
    let content = if is_off {
        None
    } else {
        let (staff, grades) = (staff.unwrap_or_default(), grades.unwrap_or_default());
        content(visit, &state, asked, &address, clock, &staff, &grades).await
    };
    let page = PlanningPage {
        is_off,
        modules: link_to(visit.guild_id(), "/modules"),
        here: address.here(),
        writes: address.to(""),
        api: api_of(visit),
        zone: clock.zone.name().to_owned(),
        content,
        text: texts(texts::TEXTS),
    };
    Ok(Some((shell, page)))
}

/// Where the script and the forms read, without writing.
fn api_of(visit: &Visit) -> String {
    format!("/api/dashboard/guilds/{}", visit.guild_id())
}

/// `?start=…&end=…`, from the first day to the end of the last one.
fn period_query(clock: &Clock, first: NaiveDate, last: NaiveDate) -> String {
    let written = |at: DateTime<Utc>| at.to_rfc3339_opts(SecondsFormat::Millis, true);
    let end = clock.midnight(last + TimeDelta::days(1)) - TimeDelta::milliseconds(1);
    format!(
        "?start={}&end={}",
        written(clock.midnight(first)),
        written(end)
    )
}
