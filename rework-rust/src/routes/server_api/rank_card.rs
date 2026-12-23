//! `/api/user/rank-card`: the card `/rank` draws for the signed-in member.
use crate::user::rank_card;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        // `rank-card/preview`, a drawing, is the bot's.
        "/api/user/rank-card" => get(rank_card::read).put(rank_card::write), name = "rank_card",
    }
}
