//! The addresses this crate answers, under `/dashboard/{guild_id}/onboarding`.
use runique::prelude::*;

use super::{
    activate, add_quest, build_structure, finish, finish_later, make_channel, make_mcp_key,
    make_staff_roles, onboarding, publish_rules, save_greeting, save_language, save_logs,
    save_moderation, save_staff, save_tickets, save_timezone, sell_item, set_up_drops,
    set_up_economy, set_up_levels, take_over,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/onboarding" => page(onboarding), name = "server_onboarding_page",
        "/dashboard/{guild_id}/onboarding/activation" => post(activate), name = "server_onboarding_activation",
        "/dashboard/{guild_id}/onboarding/channel" => post(make_channel), name = "server_onboarding_channel",
        "/dashboard/{guild_id}/onboarding/defer" => post(finish_later), name = "server_onboarding_defer",
        "/dashboard/{guild_id}/onboarding/drops" => post(set_up_drops), name = "server_onboarding_drops",
        "/dashboard/{guild_id}/onboarding/economy" => post(set_up_economy), name = "server_onboarding_economy",
        "/dashboard/{guild_id}/onboarding/finish" => post(finish), name = "server_onboarding_finish",
        "/dashboard/{guild_id}/onboarding/greeting" => post(save_greeting), name = "server_onboarding_greeting",
        "/dashboard/{guild_id}/onboarding/language" => post(save_language), name = "server_onboarding_language",
        "/dashboard/{guild_id}/onboarding/levels" => post(set_up_levels), name = "server_onboarding_levels",
        "/dashboard/{guild_id}/onboarding/logs" => post(save_logs), name = "server_onboarding_logs",
        "/dashboard/{guild_id}/onboarding/mcp-key" => post(make_mcp_key), name = "server_onboarding_mcp_key",
        "/dashboard/{guild_id}/onboarding/migration" => post(take_over), name = "server_onboarding_migration",
        "/dashboard/{guild_id}/onboarding/moderation" => post(save_moderation), name = "server_onboarding_moderation",
        "/dashboard/{guild_id}/onboarding/quest" => post(add_quest), name = "server_onboarding_quest",
        "/dashboard/{guild_id}/onboarding/roles" => post(make_staff_roles), name = "server_onboarding_roles",
        "/dashboard/{guild_id}/onboarding/rules" => post(publish_rules), name = "server_onboarding_rules",
        "/dashboard/{guild_id}/onboarding/shop" => post(sell_item), name = "server_onboarding_shop",
        "/dashboard/{guild_id}/onboarding/staff" => post(save_staff), name = "server_onboarding_staff",
        "/dashboard/{guild_id}/onboarding/structure" => post(build_structure), name = "server_onboarding_structure",
        "/dashboard/{guild_id}/onboarding/tickets" => post(save_tickets), name = "server_onboarding_tickets",
        "/dashboard/{guild_id}/onboarding/timezone" => post(save_timezone), name = "server_onboarding_timezone",
    }
}
