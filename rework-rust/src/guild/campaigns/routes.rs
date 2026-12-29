//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/campaigns`.
use runique::prelude::*;

use super::{audience, changes, read, read_report};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/campaigns" => get(read).post(changes::create), name = "campaigns",
        "/api/dashboard/guilds/{guild_id}/campaigns/audience-preview" => post(audience::preview), name = "campaign_audience_preview",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}" => patch(changes::change).delete(changes::remove), name = "campaign",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}/status" => post(changes::change_status), name = "campaign_status",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}/report" => get(read_report), name = "campaign_report",
    }
}
