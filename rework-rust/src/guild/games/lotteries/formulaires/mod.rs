//! The lotteries: `/dashboard/{guild_id}/lotteries`.
mod lottery_details;

pub use lottery_details::{LotteryDetails, MOST_OFFERS, MOST_PRIZES, OFFERS, PRIZES};
pub(crate) use lottery_details::{SOONEST, drawn_at, texts};
