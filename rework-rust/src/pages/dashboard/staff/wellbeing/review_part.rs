//! The review of the cell.
use runique::{http::request::Request as Page, prelude::*};

use super::{PART, REVIEW, texts::TEXTS};
use crate::{
    cell_review::CellReview,
    saved::{Review, Status, words_or_none},
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_wellbeing as wellbeing;
use tools::{
    answers::route_answers::read_answer,
    writing::translated_texts::{Texts, texts},
};

/// What `pages/dashboard/staff/wellbeing_review.html` shows.
#[derive(Serialize)]
struct ReviewPart<'a> {
    /// `None` when the bot didn't answer, or keeps the figures from the member.
    review: Option<CellReview<'a>>,
    text: Texts,
}

/// The cell in figures, counted again each time its tab opens.
pub(super) async fn review(visit: &Visit, request: Page) -> Result<Response, Failure> {
    let (status, counted) = tokio::join!(
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Review>(wellbeing::oversight::figures::read(
            visit.engine(),
            visit.member.clone(),
            visit.request_to("/wellbeing/stats")
        )),
    );
    let load = counted.iter().flat_map(|counted| &counted.load);
    let carrying: Vec<&str> = load.map(|entry| entry.user_id.as_str()).collect();
    let named = named_members::members(visit, &carrying).await;
    let custom = status
        .as_ref()
        .and_then(|status| status.customization.as_ref());
    let custom = words_or_none(custom);
    let part = ReviewPart {
        review: counted
            .as_ref()
            .map(|counted| CellReview::of(counted, custom, &named)),
        text: texts(TEXTS),
    };
    Ok(render_page(request, REVIEW, None, PART, &part))
}
