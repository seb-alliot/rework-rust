//! `/dashboard/{guild_id}/evaluations`: how each member of the staff worked over
//! the last 30 days.
mod routes;

use std::collections::HashMap;

use chrono_tz::Tz;
pub use routes::routes;
use runique::{http::request::Request as Page, prelude::*, success};

use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use guild_core::access::Own;
use guild_staff::evaluation::{evaluations, new_evaluations};
use tools::{
    answers::route_answers::{read_answer, read_long_answer},
    figures::measures::Score,
    forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
    page::page_links::link_to,
    writing::translated_texts::{Texts, day, number, signed, text, text_with, texts},
};

const TEMPLATE: &str = "pages/dashboard/staff/staff_evaluations.html";
/// What the button changes, for htmx.
const PART: &str = "pages/dashboard/staff/_staff_evaluations_content.html";
/// What the template calls the page.
const NAME: &str = "evaluations";
const PATH: &str = "/evaluations";
const MODULE: &str = "evaluations";
/// The days an evaluation looks at.
const PERIOD_DAYS: i64 = 30;
const MINUTES_PER_HOUR: f64 = 60.0;

const TEXTS: &[&str] = &[
    "evx_avg",
    "evx_col_activity",
    "evx_col_global",
    "evx_col_moderation",
    "evx_col_period",
    "evx_col_presence",
    "evx_col_staff",
    "evx_col_trend",
    "evx_count",
    "evx_desc",
    "evx_empty",
    "evx_empty_desc",
    "evx_generate_all",
    "evx_history",
    "evx_latest",
    "evx_title",
    "evx_total",
    "home_no_data",
];

/// `/evaluations`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    average_score: i64,
    evaluations: Vec<Evaluation>,
    latest_by_staff: Vec<Evaluation>,
    #[serde(default)]
    staff_members: Vec<StaffMember>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Evaluation {
    staff_user_id: String,
    activity_score: i64,
    moderation_score: i64,
    presence_score: i64,
    overall_score: i64,
    trend: String,
    trend_delta: i64,
    period_start: DateTime<Utc>,
    period_end: DateTime<Utc>,
    total_messages: i64,
    total_voice_minutes: i64,
    sanctions_handled: i64,
    tickets_resolved: i64,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StaffMember {
    user_id: String,
    display_name: Option<String>,
}

/// What `pages/dashboard/staff/_staff_evaluations_content.html` shows.
#[derive(Serialize)]
struct EvaluationsPage<'a> {
    is_off: bool,
    module: PageModule,
    address: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content<'a>>,
    text: Texts,
}

#[derive(Serialize)]
struct Content<'a> {
    average: Score,
    staff_count: String,
    total: String,
    latest: Vec<Row<'a>>,
    /// Empty when it would repeat the latest ones.
    history: Vec<PastRow<'a>>,
}

#[derive(Serialize)]
struct Row<'a> {
    name: &'a str,
    scores: [Score; 3],
    overall: Score,
    trend_icon: &'static str,
    trend_tone: &'static str,
    change: String,
    period: String,
}

#[derive(Serialize)]
struct PastRow<'a> {
    name: &'a str,
    overall: Score,
    summary: String,
    date: String,
}

pub async fn evaluations(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request, false).await
}

/// What `generate` answers.
#[derive(Deserialize)]
struct Generated {
    count: usize,
}

/// `POST /evaluations/generate`: evaluates the whole staff.
pub async fn generate(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let address = link_to(visit.guild_id(), PATH);
    let member = Own(visit.member.clone());
    let made = new_evaluations::generate(visit.engine(), member, PERIOD_DAYS);
    let Some(made) = read_long_answer::<Generated>(made).await else {
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &text("eval_generate_failed"));
        return Ok(refused(&request, failure, &address).await);
    };
    let said = text_with("eval_generated", &[("count", &made.count.to_string())]);
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(Redirect::to(&address).into_response());
    }
    let part = show(&engine, &visit, request, true).await?;
    Ok(if part.status() == StatusCode::NOT_FOUND {
        part
    } else {
        with_failure_message(part, &said)
    })
}

/// The page, or only its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    is_part: bool,
) -> Result<Response, Failure> {
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(evaluations::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_off = state.is_off(MODULE);
    let answer = answer.filter(|_| !is_off);
    let page = EvaluationsPage {
        is_off,
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        address: link_to(visit.guild_id(), PATH),
        content: answer.as_ref().map(|answer| Content::of(answer, &zone)),
        text: texts(TEXTS),
    };
    Ok(if is_part {
        render_page(request, PART, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

impl<'a> Content<'a> {
    fn of(answer: &'a Answer, zone: &Tz) -> Self {
        let names: HashMap<_, _> = answer
            .staff_members
            .iter()
            .filter_map(|member| Some((member.user_id.as_str(), member.display_name.as_deref()?)))
            .collect();
        // Who has left the staff keeps their identifier.
        let name = |id: &'a str| names.get(id).copied().unwrap_or(id);
        let has_history = answer.evaluations.len() > answer.latest_by_staff.len();
        let past = answer.evaluations.iter().filter(|_| has_history);
        Self {
            average: Score::of(answer.average_score),
            staff_count: answer.latest_by_staff.len().to_string(),
            total: answer.evaluations.len().to_string(),
            latest: answer
                .latest_by_staff
                .iter()
                .map(|evaluation| evaluation.row(name(&evaluation.staff_user_id), zone))
                .collect(),
            history: past
                .map(|evaluation| evaluation.past_row(name(&evaluation.staff_user_id), zone))
                .collect(),
        }
    }
}

impl Evaluation {
    fn row<'a>(&self, name: &'a str, zone: &Tz) -> Row<'a> {
        let (trend_icon, trend_tone) = match self.trend.as_str() {
            "UP" => ("trending-up", "success"),
            "DOWN" => ("trending-down", "danger"),
            _ => ("minus", "neutral"),
        };
        Row {
            name,
            scores: [
                self.activity_score,
                self.moderation_score,
                self.presence_score,
            ]
            .map(Score::of),
            overall: Score::of(self.overall_score),
            trend_icon,
            trend_tone,
            change: signed(self.trend_delta),
            period: format!(
                "{} – {}",
                day(&self.period_start, zone),
                day(&self.period_end, zone)
            ),
        }
    }

    fn past_row<'a>(&self, name: &'a str, zone: &Tz) -> PastRow<'a> {
        let hours = (self.total_voice_minutes as f64 / MINUTES_PER_HOUR).round() as i64;
        PastRow {
            name,
            overall: Score::of(self.overall_score),
            summary: text_with(
                "evx_history_line",
                &[
                    ("messages", &number(self.total_messages)),
                    ("hours", &number(hours)),
                    ("sanctions", &number(self.sanctions_handled)),
                    ("tickets", &number(self.tickets_resolved)),
                ],
            ),
            date: day(&self.created_at, zone),
        }
    }
}
