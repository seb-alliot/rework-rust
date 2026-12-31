//! The questions of the day: `/dashboard/{guild_id}/daily-questions`.
mod new_question;
mod series_details;

pub use new_question::NewQuestion;
pub(crate) use series_details::NUMBERS;
pub use series_details::SeriesDetails;
