//! The lotteries: `/dashboard/{guild_id}/lotteries`.
mod lottery_details;
mod lottery_form;

pub use lottery_details::LotteryDetails;
pub use lottery_form::{LotteryForm, MOST_OFFERS, MOST_PRIZES, OFFERS, PRIZES};
