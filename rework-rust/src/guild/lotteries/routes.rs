//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    cancelling, deliver, drafts,
    drawing::{self, another_winner},
    listing, member_purchases, overview, prize_payout, public_page, publishing, remove, requests,
    sales,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/lotteries" => get(listing::read).post(drafts::create), name = "lotteries",
        "/api/dashboard/guilds/{guild_id}/lotteries/overview" => get(overview::read), name = "lotteries_overview",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}" => delete(remove).put(drafts::change), name = "lottery",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/publish" => post(publishing::publish), name = "lottery_publish",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/draw" => post(drawing::draw), name = "lottery_draw",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/cancel" => post(cancelling::cancel), name = "lottery_cancel",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/retry-prizes" => post(prize_payout::retry), name = "lottery_retry_prizes",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/requests/{request_id}/{decision}" => post(requests::decide), name = "lottery_request",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/winners/{winner_id}/reroll" => post(another_winner::draw_again), name = "lottery_reroll",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/winners/{winner_id}/delivered" => post(deliver), name = "lottery_prize_delivered",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/members/{user_id}" => get(member_purchases::read), name = "lottery_member_purchases",
        "/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}/stats" => get(sales::read), name = "lottery_sales",
        "/api/public/guilds/{guild_id}/lotteries" => get(public_page::read), name = "public_lotteries",
        "/api/public/guilds/{guild_id}/lotteries/{lottery_id}" => get(public_page::read_one), name = "public_lottery",
    }
}
