//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/campaigns`.
use runique::prelude::*;

use super::{changes, read, read_report};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/campaigns" => get(read).post(changes::create), name = "campaigns",
        // Counting the audience takes every member of the server: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/campaigns/audience-preview" => post(forward_to_bot), name = "campaign_audience_preview",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}" => patch(changes::change).delete(changes::remove), name = "campaign",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}/status" => post(changes::change_status), name = "campaign_status",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}/report" => get(read_report), name = "campaign_report",
    }
}
