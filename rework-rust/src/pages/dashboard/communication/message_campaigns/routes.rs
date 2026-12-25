//! The addresses this crate answers, under `/dashboard/{guild_id}/campaigns`.
use runique::prelude::*;

use super::{campaigns, change_campaign, count_audience, create_campaign, new_step};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/campaigns" => page(campaigns), name = "server_campaigns",
        "/dashboard/{guild_id}/campaigns/audience" => post(count_audience), name = "server_campaigns_audience",
        "/dashboard/{guild_id}/campaigns/messages/new" => post(create_campaign), name = "server_campaigns_create",
        "/dashboard/{guild_id}/campaigns/messages/{campaign_id}/{deed}" => post(change_campaign), name = "server_campaign_action",
        "/dashboard/{guild_id}/campaigns/steps/new" => page(new_step), name = "server_campaigns_new_step",
    }
}
