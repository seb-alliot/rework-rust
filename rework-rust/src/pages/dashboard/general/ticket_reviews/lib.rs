//! `/dashboard/{guild_id}/ticket-reviews`: what the members think of the
//! support, for who doesn't have the Tickets page. The Satisfaction tab of the
//! tickets shows the same.
mod asked;
mod bot_answers;
mod feed;
mod figures;
mod removal;
mod routes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use asked::{Asked, Links};
use base_web::response::Failure;
use bot_answers::{Found, Overall, Trend};
use dashboard_frame::{
    layout::page_frame,
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use feed::Feed;
use figures::{Evolution, Rated, ShareRow, StaffCard};
use guild_tickets::quality::satisfaction;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    writing::translated_texts::Texts,
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/general/ticket_reviews.html";

/// What its filters change, for htmx.
const PART: &str = "pages/dashboard/general/_ticket_reviews_content.html";

const PATH: &str = "/ticket-reviews";

/// The reviews of a page.
const PAGE_SIZE: u32 = 15;

const HIGHEST: f64 = 5.0;

pub const TEXTS: &[&str] = &[
    "common_delete",
    "e1_tickets_err_load_satisfaction",
    "e1_tickets_sat_by_staff",
    "e1_tickets_sat_empty",
    "e1_tickets_sat_no_review",
    "e1_tickets_sat_no_staff_data",
    "nav_ticket_reviews",
    "th_compare_previous",
    "th_period",
    "th_previous_period",
    "tks2_all_time",
    "tks2_avg",
    "tks2_distribution",
    "tks2_empty_desc",
    "tks2_feed_title",
    "tks2_handled_by",
    "tks2_intro",
    "tks2_no_match",
    "tks2_reset",
    "tks2_review_delete",
    "tks2_review_delete_desc",
    "tks2_review_delete_title",
    "tks2_review_request_delete",
    "tks2_search_aria",
    "tks2_search_ph",
    "tks2_trend_label",
    "tks2_view_ticket",
];

const RATINGS: [(&str, &str); 5] = [
    ("5", "e1_tickets_sat_rating_5"),
    ("4", "e1_tickets_sat_rating_4"),
    ("3", "e1_tickets_sat_rating_3"),
    ("2", "e1_tickets_sat_rating_2"),
    ("1", "e1_tickets_sat_rating_1"),
];

/// What `components/tickets/reviews.html` shows.
#[derive(Serialize)]
pub struct ReviewsPage {
    periods: Vec<PageTab>,
    comparison: PageTab,
    /// Before any review.
    is_empty: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// The address without any filter.
    here: String,
    /// The reader deletes the reviews.
    deletes: bool,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content {
    average: Rated,
    responses: String,
    shares: Vec<ShareRow>,
    /// `None` when the bot doesn't answer.
    evolution: Option<Evolution>,
    staff: Vec<StaffCard>,
    feed: Feed,
}

pub async fn ticket_reviews(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, page) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        load(&visit, asked, PATH, None),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "reviews", &page))
}

/// The reviews, at `path`; their authors lead to their file when `files` is
/// given.
pub async fn load(
    visit: &Visit,
    asked: Asked,
    path: &str,
    files: Option<&MemberFiles<'_>>,
) -> ReviewsPage {
    let asked = asked.checked();
    let (trend_path, reviews_path) = (
        format!("/satisfaction/trend?days={}", asked.days),
        asked.reviews_path(),
    );
    let (overall, trend, found) = tokio::join!(
        read_answer::<Overall>(satisfaction::read(visit.engine(), visit.member.clone())),
        read_answer::<Trend>(async {
            satisfaction::read_trend(visit.engine(), visit.member.clone(), query_in(&trend_path)?)
                .await
        }),
        read_answer::<Found>(async {
            satisfaction::read_reviews(
                visit.engine(),
                visit.member.clone(),
                query_in(&reviews_path)?,
            )
            .await
        }),
    );
    let deletes = visit.member.access.can_manage_settings();
    let links = Links {
        asked: &asked,
        guild_id: visit.guild_id(),
        path,
        deletes,
        files,
    };
    links.page(overall, trend.as_ref(), found)
}
