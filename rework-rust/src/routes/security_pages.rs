//! The pages of the Security section written with Tera: the overview, the
//! filters, the anti-raid, the accounts, Aegis and the sanctions.
use crate::pages::dashboard;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security" => get(dashboard::security::overview::overview), name = "server_security",
        "/dashboard/{guild_id}/security/aegis" => get(dashboard::security::aegis::aegis), name = "server_aegis",
        "/dashboard/{guild_id}/security/accounts" => get(dashboard::security::double_accounts::double_accounts), name = "server_double_accounts",
        "/dashboard/{guild_id}/security/accounts/{tab}" => get(dashboard::security::double_accounts::double_accounts), name = "server_double_accounts_tab",
        "/dashboard/{guild_id}/security/anti-raid" => get(dashboard::security::anti_raid::anti_raid), name = "server_anti_raid",
        "/dashboard/{guild_id}/security/anti-raid/{tab}" => get(dashboard::security::anti_raid::anti_raid), name = "server_anti_raid_tab",
        "/dashboard/{guild_id}/security/quick-setup" => get(dashboard::security::quick_setup::quick_setup), name = "server_security_quick_setup",
        "/dashboard/{guild_id}/security/filters" => get(dashboard::security::automod_filters::automod_filters), name = "server_automod_filters",
        "/dashboard/{guild_id}/security/filters/behavioral" => get(dashboard::security::behavioral_filter::behavioral_filter), name = "server_behavioral_filter",
        "/dashboard/{guild_id}/security/filters/emojis" => get(dashboard::security::emoji_bans::emoji_bans), name = "server_emoji_bans",
        "/dashboard/{guild_id}/security/filters/simulator" => get(dashboard::security::automod_simulator::automod_simulator), name = "server_automod_simulator",
        "/dashboard/{guild_id}/security/filters/tags" => get(dashboard::security::tag_automod::tag_automod), name = "server_tag_automod",
        "/dashboard/{guild_id}/security/filters/{tab}" => get(dashboard::security::automod_filters::automod_filters), name = "server_automod_filters_tab",
        "/dashboard/{guild_id}/security/filters/nicknames" => get(dashboard::security::nickname_moderation::nickname_moderation), name = "server_nicknames",
        "/dashboard/{guild_id}/security/filters/nicknames/{list}" => get(dashboard::security::nickname_moderation::nickname_moderation), name = "server_nicknames_list",
        "/dashboard/{guild_id}/security/filters/servers" => get(dashboard::security::server_filters::server_filters), name = "server_filters",
        "/dashboard/{guild_id}/security/sanctions" => get(dashboard::security::sanctions::sanctions), name = "server_sanctions",
        "/dashboard/{guild_id}/security/sanctions/{tab}" => get(dashboard::security::sanctions::sanctions), name = "server_sanctions_tab",
    }
}
