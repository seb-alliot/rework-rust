//! The pages of the Security section written with Tera: the overview, the
//! filters, the anti-raid, the accounts, Aegis and the sanctions.
use super::dashboard_pages::page;
use crate::pages::dashboard;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security" => page(dashboard::security::overview::overview), name = "server_security",
        "/dashboard/{guild_id}/security/aegis" => page(dashboard::security::aegis::aegis), name = "server_aegis",
        "/dashboard/{guild_id}/security/accounts" => page(dashboard::security::double_accounts::double_accounts), name = "server_double_accounts",
        "/dashboard/{guild_id}/security/accounts/{tab}" => page(dashboard::security::double_accounts::double_accounts), name = "server_double_accounts_tab",
        "/dashboard/{guild_id}/security/anti-raid" => page(dashboard::security::anti_raid::anti_raid), name = "server_anti_raid",
        "/dashboard/{guild_id}/security/anti-raid/{tab}" => page(dashboard::security::anti_raid::anti_raid), name = "server_anti_raid_tab",
        "/dashboard/{guild_id}/security/quick-setup" => page(dashboard::security::quick_setup::quick_setup), name = "server_security_quick_setup",
        "/dashboard/{guild_id}/security/filters" => page(dashboard::security::automod_filters::automod_filters), name = "server_automod_filters",
        "/dashboard/{guild_id}/security/filters/behavioral" => page(dashboard::security::behavioral_filter::behavioral_filter), name = "server_behavioral_filter",
        "/dashboard/{guild_id}/security/filters/emojis" => page(dashboard::security::emoji_bans::emoji_bans), name = "server_emoji_bans",
        "/dashboard/{guild_id}/security/filters/simulator" => page(dashboard::security::automod_simulator::automod_simulator), name = "server_automod_simulator",
        "/dashboard/{guild_id}/security/filters/tags" => page(dashboard::security::tag_automod::tag_automod), name = "server_tag_automod",
        "/dashboard/{guild_id}/security/filters/{tab}" => page(dashboard::security::automod_filters::automod_filters), name = "server_automod_filters_tab",
        "/dashboard/{guild_id}/security/filters/nicknames" => page(dashboard::security::nickname_moderation::nickname_moderation), name = "server_nicknames",
        "/dashboard/{guild_id}/security/filters/nicknames/{list}" => page(dashboard::security::nickname_moderation::nickname_moderation), name = "server_nicknames_list",
        "/dashboard/{guild_id}/security/filters/servers" => page(dashboard::security::server_filters::server_filters), name = "server_filters",
        "/dashboard/{guild_id}/security/sanctions" => page(dashboard::security::sanctions::sanctions), name = "server_sanctions",
        "/dashboard/{guild_id}/security/sanctions/{tab}" => page(dashboard::security::sanctions::sanctions), name = "server_sanctions_tab",
    }
}
