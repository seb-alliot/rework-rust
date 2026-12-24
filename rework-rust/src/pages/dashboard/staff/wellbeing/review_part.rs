//! The review of the cell.
use runique::prelude::*;

use super::{PART, REVIEW, texts::TEXTS};
use crate::{
    cell_review::CellReview,
    saved::{Customization, Review, Status},
};
use base::common::web::response::Failure;
use guild_wellbeing as wellbeing;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::form_choices,
    page::member_visit::Visit,
    writing::translated_texts::{Texts, texts},
};

/// What `pages/dashboard/staff/wellbeing_review.html` shows.
#[derive(Serialize)]
struct ReviewPart {
    /// `None` when the bot didn't answer, or keeps the figures from the member.
    review: Option<CellReview>,
    text: Texts,
}

/// The cell in figures, counted again each time its tab opens.
pub(super) async fn review(visit: Visit) -> Result<Response, Failure> {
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
    let review = match counted {
        Some(counted) => {
            let carrying: Vec<&str> = counted
                .load
                .iter()
                .map(|entry| entry.user_id.as_str())
                .collect();
            let named = form_choices::members(&visit, &carrying).await;
            let no_custom = Customization::default();
            let custom = status
                .as_ref()
                .and_then(|status| status.customization.as_ref());
            Some(CellReview::of(
                &counted,
                custom.unwrap_or(&no_custom),
                &named,
            ))
        }
        None => None,
    };
    let part = ReviewPart {
        review,
        text: texts(TEXTS),
    };
    Ok(visit.show_part(REVIEW, PART, &part).await)
}
