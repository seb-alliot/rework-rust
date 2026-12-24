//! The addresses this crate answers.
use runique::prelude::*;

use super::{deliver, drafts, listing, member_purchases, overview, public_page, remove, sales};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/lotteries" => get(listing::read).post(drafts::create), name = "lotteries",
        "/api/dashboard/guilds/{guild_id}/lotteries/overview" => get(overview::read), name = "lotteries_overview",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}" => delete(remove).get(forward_to_bot).put(drafts::change), name = "lottery",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/winners/{winner_id}/delivered" => post(deliver), name = "lottery_prize_delivered",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/members/{user_id}" => get(member_purchases::read), name = "lottery_member_purchases",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/stats" => get(sales::read), name = "lottery_sales",
        "/api/public/guilds/{guild_id}/lotteries" => get(public_page::read), name = "public_lotteries",
        "/api/public/guilds/{guild_id}/lotteries/{lottery_id}" => get(public_page::read_one), name = "public_lottery",
    }
}
