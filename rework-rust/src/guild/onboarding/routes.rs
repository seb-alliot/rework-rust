//! The addresses this crate answers.
use runique::prelude::*;

use super::{complete, landing_funnel, read, save_setup};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/onboarding/state" => get(read).put(save_setup), name = "onboarding_state",
        "/api/dashboard/guilds/{guild_id}/onboarding/complete" => post(complete), name = "onboarding_complete",
        // Another site asking first whether it may send is answered by the bot, as before.
        "/api/public/funnel" => post(landing_funnel::record_visit_step).options(forward_to_bot), name = "landing_funnel",
    }
}
