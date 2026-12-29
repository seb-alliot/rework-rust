//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/reputation`.
use runique::prelude::*;

use super::{member_summary, overview, settings, staff_changes, votes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/reputation" => get(overview::read), name = "reputation",
        "/api/dashboard/guilds/{guild_id}/reputation/config" => patch(settings::change), name = "reputation_settings",
        "/api/dashboard/guilds/{guild_id}/reputation/votes" => get(votes::read), name = "reputation_votes",
        "/api/dashboard/guilds/{guild_id}/reputation/votes/{vote_id}" => delete(staff_changes::remove_vote), name = "reputation_vote",
        "/api/dashboard/guilds/{guild_id}/reputation/members/{user_id}" => get(member_summary::read), name = "reputation_member",
        "/api/dashboard/guilds/{guild_id}/reputation/adjustments" => post(staff_changes::adjust), name = "reputation_adjustments",
        "/api/dashboard/guilds/{guild_id}/reputation/reset" => post(staff_changes::reset), name = "reputation_reset",
    }
}
