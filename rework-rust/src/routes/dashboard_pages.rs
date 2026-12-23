//! The pages written with Tera, in `templates/`.
use crate::pages::{
    administration, components, dashboard, evidence_file, login, member_space, my_servers,
    my_wrapped, public_pages, public_profile, shop,
};
use runique::prelude::*;

pub fn routes() -> Routes {
    outside_dashboard()
        .merge(in_dashboard())
        .merge(analytics())
        .merge(moderation())
        .merge(of_servers())
        .merge(console())
}

/// The pages without the dashboard's menu. Apart from the others: the macro
/// goes one level deeper for each route.
fn outside_dashboard() -> Routes {
    urlpatterns! {
        "/boutique/{guild_id}" => get(shop::shop_page), name = "shop",
        "/login" => get(login::login), name = "login_page",
        "/palette" => get(dashboard::layout::command_palette::without_server), name = "command_palette",
        "/me" => get(member_space::member_space), name = "member_space_page",
        "/servers" => get(my_servers::my_servers), name = "my_servers_page",
        "/sanction-evidence/{file_id}" => get(evidence_file::evidence_file), name = "sanction_evidence_page",
        "/profile/{user_id}" => get(public_profile::public_profile), name = "public_profile_page",
        "/form/{form_id}" => get(public_pages::form::public_form), name = "public_form_page",
        "/appeal/{guild_id}" => get(public_pages::appeal::public_appeal), name = "public_appeal_page",
        "/transcripts/{transcript_id}" => get(public_pages::transcript::transcript), name = "transcript_page",
        "/support/track/{token}" => get(public_pages::support::tracked_ticket), name = "support_ticket_page",
        "/support/{guild_id}" => get(public_pages::support::new_ticket), name = "support_page",
        "/verify/{guild_id}/{token}" => get(public_pages::verification::verification), name = "verification_page",
        "/verify" => get(public_pages::verification::verification_refused), name = "verification_refused_page",
        "/wrapped" => get(my_wrapped::my_wrapped), name = "my_wrapped_page",
        "/w/s/{guild_id}" => get(public_pages::wrapped::server_wrapped), name = "server_wrapped_page",
        "/w/{token}" => get(public_pages::wrapped::shared_wrapped), name = "shared_wrapped_page",
    }
}

/// What a server shows anyone, under its own address: each page answers 404 to
/// what isn't the id of a server.
fn of_servers() -> Routes {
    use public_pages::server;

    urlpatterns! {
        "/{guild_id}/news" => get(server::news::news), name = "public_news_page",
        "/{guild_id}/leveling/classement" => get(server::leveling::leveling), name = "public_leveling_page",
        "/{guild_id}/leveling/classement/{user_id}" => get(server::leveling::leveling), name = "public_leveling_member_page",
        "/{guild_id}/prestige/classement" => get(server::prestige::prestige), name = "public_prestige_page",
        "/{guild_id}/leveling/clan" => get(server::clans::war::clan), name = "public_leveling_clan_page",
        "/{guild_id}/clan" => get(server::clans::war::clan), name = "public_clan_page",
        "/{guild_id}/rpg" => get(server::clans::rpg::quests_and_raid), name = "public_rpg_page",
        "/{guild_id}/clan-rpg" => get(server::clans::board::board), name = "public_clan_board_page",
        "/{guild_id}/giveaways" => get(server::giveaways::giveaways), name = "public_giveaways_page",
        "/{guild_id}/giveaways/{giveaway_id}" => get(server::giveaways::giveaways), name = "public_giveaway_page",
        "/{guild_id}/lotteries" => get(server::lotteries::lotteries), name = "public_lotteries_page",
        "/{guild_id}/lotteries/{lottery_id}" => get(server::lotteries::lotteries), name = "public_lottery_page",
        "/{guild_id}/tournaments/{event_id}" => get(server::events::tournament::tournament), name = "public_event_tournament_page",
        "/{guild_id}/brackets/{tournament_id}" => get(server::bracket::bracket), name = "public_bracket_page",
        "/{guild_id}/quiz/{event_id}" => get(server::events::quiz::quiz), name = "public_quiz_page",
        "/{guild_id}/quiz/{event_id}/presentation" => get(server::events::quiz::presentation), name = "public_quiz_presentation_page",
    }
}

/// The console of those who administer the bot. Its other pages are the Svelte
/// dashboard's.
fn console() -> Routes {
    urlpatterns! {
        "/admin" => get(administration::overview::overview), name = "administration_page",
        "/admin/activation" => get(administration::activation::activation), name = "administration_activation_page",
        "/admin/activity" => get(administration::activity::activity), name = "administration_activity_page",
        "/admin/audit" => get(administration::audit::audit), name = "administration_audit_page",
        "/admin/feedback" => get(administration::feedback::feedback), name = "administration_feedback_page",
        "/admin/instances" => get(administration::instances::instances), name = "administration_instances_page",
        "/admin/security" => get(administration::security::security), name = "administration_security_page",
        "/admin/servers" => get(administration::servers::servers), name = "administration_servers_page",
        "/admin/support-server" => get(administration::support_server::support_server), name = "administration_support_server_page",
        "/admin/whitelabel" => get(administration::whitelabel::whitelabel), name = "administration_whitelabel_page",
        "/admin/wrapped" => get(administration::wrapped::wrapped), name = "administration_wrapped_page",
        "/admin/servers/{guild_id}" => get(administration::server_sheet::server_sheet), name = "administration_server_page",
    }
}

fn in_dashboard() -> Routes {
    urlpatterns! {
        "/dashboard" => get(dashboard::first_server), name = "first_server",
        "/dashboard/{guild_id}" => get(dashboard::general::home::home), name = "server_home",
        "/dashboard/{guild_id}/palette" => get(dashboard::layout::command_palette::of_server), name = "server_command_palette",
        "/dashboard/{guild_id}/notifications" => get(dashboard::general::notifications::notifications), name = "server_notifications",
        "/dashboard/{guild_id}/userSettings" => get(dashboard::general::user_settings::user_settings), name = "server_user_settings",
        "/dashboard/{guild_id}/userSettings/{tab}" => get(dashboard::general::user_settings::user_settings), name = "server_user_settings_tab",
        "/dashboard/{guild_id}/profile" => get(dashboard::general::profile::profile), name = "server_profile",
        "/dashboard/{guild_id}/profile/{first}" => get(dashboard::general::profile::profile), name = "server_profile_first",
        "/dashboard/{guild_id}/profile/{first}/{second}" => get(dashboard::general::profile::profile), name = "server_profile_second",
        "/dashboard/{guild_id}/doing-lists" => get(dashboard::staff::doing_lists::doing_lists), name = "server_doing_lists",
        "/dashboard/{guild_id}/doing-lists/{list_id}" => get(dashboard::staff::doing_lists::doing_lists), name = "server_doing_list",
        "/dashboard/{guild_id}/planning" => get(dashboard::staff::planning::planning), name = "server_planning",
        "/dashboard/{guild_id}/planning/{tab}" => get(dashboard::staff::planning::planning), name = "server_planning_tab",
        "/dashboard/{guild_id}/evaluations" => get(dashboard::staff::staff_evaluations::evaluations), name = "server_evaluations",
        "/dashboard/{guild_id}/staff-management" => get(dashboard::staff::staff_management::staff_management), name = "server_staff_management",
        "/dashboard/{guild_id}/staff-management/{tab}" => get(dashboard::staff::staff_management::staff_management), name = "server_staff_management_tab",
        "/dashboard/{guild_id}/tickets" => get(dashboard::staff::tickets::tickets), name = "server_tickets",
        "/dashboard/{guild_id}/tickets/{tab}" => get(dashboard::staff::tickets::tickets), name = "server_tickets_tab",
        "/dashboard/{guild_id}/recruitment" => get(dashboard::staff::recruitment::recruitment), name = "server_recruitment",
        "/dashboard/{guild_id}/recruitment/candidatures.csv" => get(dashboard::staff::recruitment::export::csv), name = "server_recruitment_csv",
        "/dashboard/{guild_id}/recruitment/candidatures.json" => get(dashboard::staff::recruitment::export::json), name = "server_recruitment_json",
        "/dashboard/{guild_id}/tutoring" => get(dashboard::staff::tutoring::tutoring), name = "server_tutoring",
        "/dashboard/{guild_id}/tutoring/{view}" => get(dashboard::staff::tutoring::tutoring), name = "server_tutoring_view",
        "/dashboard/{guild_id}/wellbeing" => get(dashboard::staff::wellbeing::wellbeing), name = "server_wellbeing",
        "/dashboard/{guild_id}/alerts" => get(dashboard::configuration::alert_settings::alert_settings), name = "server_alerts",
        "/dashboard/{guild_id}/backups" => get(dashboard::configuration::server_backups::backups), name = "server_backups",
        "/dashboard/{guild_id}/billing" => get(dashboard::configuration::billing::billing), name = "server_billing",
        "/dashboard/{guild_id}/fun" => get(dashboard::community::game_channels::fun), name = "server_fun",
        "/dashboard/{guild_id}/fun/{tab}" => get(dashboard::community::game_channels::fun), name = "server_fun_tab",
        "/dashboard/{guild_id}/birthdays" => get(dashboard::community::birthdays::birthdays), name = "server_birthdays",
        "/dashboard/{guild_id}/birthdays/{tab}" => get(dashboard::community::birthdays::birthdays), name = "server_birthdays_tab",
        "/dashboard/{guild_id}/giveaways" => get(dashboard::community::giveaways::giveaways), name = "server_giveaways",
        "/dashboard/{guild_id}/giveaways/{tab}" => get(dashboard::community::giveaways::giveaways), name = "server_giveaways_tab",
        "/dashboard/{guild_id}/economy" => get(dashboard::economy::server_economy::economy), name = "server_economy",
        "/dashboard/{guild_id}/economy-setup" => get(dashboard::economy::server_economy::quick_setup::quick_setup), name = "server_economy_setup",
        "/dashboard/{guild_id}/economy/{tab}" => get(dashboard::economy::server_economy::economy), name = "server_economy_tab",
        "/dashboard/{guild_id}/leveling" => get(dashboard::leveling::member_levels::member_levels), name = "server_leveling",
        "/dashboard/{guild_id}/leveling/{tab}" => get(dashboard::leveling::member_levels::member_levels), name = "server_leveling_tab",
        "/dashboard/{guild_id}/clans" => get(dashboard::leveling::clans::clans), name = "server_clans",
        "/dashboard/{guild_id}/clans/{tab}" => get(dashboard::leveling::clans::clans), name = "server_clans_tab",
        "/dashboard/{guild_id}/prestige" => get(dashboard::leveling::prestige::prestige), name = "server_prestige",
        "/dashboard/{guild_id}/prestige/{tab}" => get(dashboard::leveling::prestige::prestige), name = "server_prestige_tab",
        "/dashboard/{guild_id}/marketplace" => get(dashboard::economy::marketplace::marketplace), name = "server_marketplace",
        "/dashboard/{guild_id}/marketplace/{tab}" => get(dashboard::economy::marketplace::marketplace), name = "server_marketplace_tab",
        "/dashboard/{guild_id}/mcp-settings" => get(dashboard::configuration::ai_connection::mcp_settings), name = "server_mcp_settings",
        "/dashboard/{guild_id}/migration" => get(dashboard::configuration::bot_migration::migration), name = "server_migration",
        "/dashboard/{guild_id}/modules" => get(dashboard::configuration::modules::modules), name = "server_modules",
        "/dashboard/{guild_id}/automations" => get(dashboard::configuration::modules::modules), name = "server_automations",
        "/dashboard/{guild_id}/partnerships" => get(dashboard::general::retired_feature::partnerships), name = "server_partnerships",
        "/dashboard/{guild_id}/partnerships/{*rest}" => get(dashboard::general::retired_feature::partnerships), name = "server_partnerships_rest",
        "/dashboard/{guild_id}/daily-algo" => get(dashboard::general::retired_feature::daily_algo), name = "server_daily_algo",
        "/dashboard/{guild_id}/daily-algo/{*rest}" => get(dashboard::general::retired_feature::daily_algo), name = "server_daily_algo_rest",
        "/dashboard/{guild_id}/channel-health" => get(dashboard::configuration::channel_health::channel_health), name = "server_channel_health",
        "/dashboard/{guild_id}/channel-health/{tab}" => get(dashboard::configuration::channel_health::channel_health), name = "server_channel_health_tab",
        "/dashboard/{guild_id}/channels-management" => get(dashboard::configuration::channels_management::channels_management), name = "server_channels",
        "/dashboard/{guild_id}/channels-management/{tab}" => get(dashboard::configuration::channels_management::channels_management), name = "server_channels_tab",
        "/dashboard/{guild_id}/network" => get(dashboard::integrations::server_network::network), name = "server_network",
        "/dashboard/{guild_id}/public-pages" => get(dashboard::configuration::public_pages::public_pages), name = "server_public_pages",
        "/dashboard/{guild_id}/management" => get(dashboard::configuration::management_center::management_center), name = "server_management",
        "/dashboard/{guild_id}/management/{section}" => get(dashboard::configuration::management_center::management_center), name = "server_management_section",
        "/dashboard/{guild_id}/setup" => get(dashboard::general::server_setup::setup), name = "server_setup",
        "/dashboard/{guild_id}/quests" => get(dashboard::economy::quests::quests), name = "server_quests",
        "/dashboard/{guild_id}/rpg" => get(dashboard::economy::rpg::rpg), name = "server_rpg",
        "/dashboard/{guild_id}/rpg/{tab}" => get(dashboard::economy::rpg::rpg), name = "server_rpg_tab",
        "/dashboard/{guild_id}/schedules" => get(dashboard::configuration::scheduled_tasks::schedules), name = "server_schedules",
        "/dashboard/{guild_id}/embed-builder" => get(dashboard::communication::embed_builder::embed_builder), name = "server_embed_builder",
        "/dashboard/{guild_id}/news" => get(dashboard::communication::news::news), name = "server_news",
        "/dashboard/{guild_id}/news/{tab}" => get(dashboard::communication::news::news), name = "server_news_tab",
        "/dashboard/{guild_id}/social-networks" => get(dashboard::communication::social_networks::social_networks), name = "server_social_networks",
        "/dashboard/{guild_id}/social-networks/{tab}" => get(dashboard::communication::social_networks::social_networks), name = "server_social_networks_tab",
        "/dashboard/{guild_id}/regulation" => get(dashboard::communication::regulation::regulation), name = "server_regulation",
        "/dashboard/{guild_id}/regulation/{tab}" => get(dashboard::communication::regulation::regulation), name = "server_regulation_tab",
        "/dashboard/{guild_id}/announcement" => get(dashboard::communication::welcome_messages::announcement), name = "server_announcement",
        "/dashboard/{guild_id}/announcement/{tab}" => get(dashboard::communication::welcome_messages::announcement), name = "server_announcement_tab",
        "/dashboard/{guild_id}/welcome" => get(dashboard::communication::welcome_messages::welcome), name = "server_welcome",
        "/dashboard/{guild_id}/welcome/{tab}" => get(dashboard::communication::welcome_messages::welcome), name = "server_welcome_tab",
        "/dashboard/{guild_id}/campaigns" => get(dashboard::communication::message_campaigns::campaigns), name = "server_campaigns",
        "/dashboard/{guild_id}/channel-links" => get(dashboard::integrations::linked_channels::linked_channels), name = "server_channel_links",
        "/dashboard/{guild_id}/command-access" => get(dashboard::configuration::command_access::command_access), name = "server_command_access",
        "/dashboard/{guild_id}/custom-bot" => get(dashboard::configuration::bot_identity::custom_bot), name = "server_custom_bot",
        "/dashboard/{guild_id}/lotteries" => get(dashboard::economy::lotteries::lotteries), name = "server_lotteries",
        "/dashboard/{guild_id}/seasons" => get(dashboard::leveling::seasons::seasons), name = "server_seasons",
        "/dashboard/{guild_id}/drops" => get(dashboard::leveling::drops::drops), name = "server_drops",
        "/dashboard/{guild_id}/staff-server" => get(dashboard::integrations::staff_servers::staff_server), name = "server_staff_server",
        "/dashboard/{guild_id}/webhooks" => get(dashboard::integrations::outgoing_webhooks::webhooks), name = "server_webhooks",
        "/dashboard/{guild_id}/ticket-reviews" => get(dashboard::general::ticket_reviews::ticket_reviews), name = "server_ticket_reviews",
        "/dashboard/{guild_id}/reputation" => get(dashboard::community::reputation::reputation), name = "server_reputation",
        "/dashboard/{guild_id}/reputation/{tab}" => get(dashboard::community::reputation::reputation), name = "server_reputation_tab",
        "/dashboard/{guild_id}/reaction-roles" => get(dashboard::community::reaction_roles::reaction_roles), name = "server_reaction_roles",
        "/dashboard/{guild_id}/starboard" => get(dashboard::community::starboard::starboard), name = "server_starboard",
        "/dashboard/{guild_id}/starboard/{tab}" => get(dashboard::community::starboard::starboard), name = "server_starboard_tab",
        "/dashboard/{guild_id}/triggers" => get(dashboard::community::workflows::workflows), name = "server_triggers",
        "/dashboard/{guild_id}/workflows" => get(dashboard::community::workflows::workflows), name = "server_workflows",
        "/dashboard/{guild_id}/site" => get(dashboard::community::site::site), name = "server_site",
        "/dashboard/{guild_id}/site/edit/{page_id}" => get(dashboard::community::site::page_editor::page_editor), name = "server_site_page_editor",
        "/dashboard/{guild_id}/site/{tab}" => get(dashboard::community::site::site), name = "server_site_tab",
        "/dashboard/{guild_id}/suggestions" => get(dashboard::community::suggestions::suggestions), name = "server_suggestions",
        "/dashboard/{guild_id}/suggestions/{tab}" => get(dashboard::community::suggestions::suggestions), name = "server_suggestions_tab",
        "/dashboard/{guild_id}/tournaments" => get(dashboard::community::tournaments::tournaments), name = "server_tournaments",
        "/dashboard/{guild_id}/tournaments/studio" => get(dashboard::community::tournaments::studio_format), name = "server_tournaments_studio",
        "/dashboard/{guild_id}/updates" => get(dashboard::general::kotbo_updates::updates), name = "server_updates",
        "/dev/components" => get(components::components_page), name = "components",
    }
}

/// The figures of the server and the sheets they lead to:
/// `pages/dashboard/general/server_analytics/`.
fn analytics() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/analytics" => get(dashboard::general::server_analytics::analytics), name = "server_analytics",
        "/dashboard/{guild_id}/analytics/{tab}" => get(dashboard::general::server_analytics::analytics), name = "server_analytics_tab",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}" => get(dashboard::general::server_analytics::channel_sheet::channel_sheet), name = "server_channel_sheet",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}/{tab}" => get(dashboard::general::server_analytics::channel_sheet::channel_sheet), name = "server_channel_sheet_tab",
        "/dashboard/{guild_id}/analytics/categories/{category_id}" => get(dashboard::general::server_analytics::category_sheet::category_sheet), name = "server_category_sheet",
        "/dashboard/{guild_id}/analytics/categories/{category_id}/{tab}" => get(dashboard::general::server_analytics::category_sheet::category_sheet), name = "server_category_sheet_tab",
        "/dashboard/{guild_id}/analytics/servers/{server_id}" => get(dashboard::general::server_analytics::server_sheet::server_sheet), name = "server_other_server_sheet",
        "/dashboard/{guild_id}/analytics/servers/{server_id}/{tab}" => get(dashboard::general::server_analytics::server_sheet::server_sheet), name = "server_other_server_sheet_tab",
        "/dashboard/{guild_id}/pulse" => get(dashboard::general::server_pulse::pulse), name = "server_pulse",
        "/dashboard/{guild_id}/pulse/{tab}" => get(dashboard::general::server_pulse::pulse), name = "server_pulse_tab",
    }
}

/// The members, what they wrote and what happened: `pages/dashboard/moderation/`.
fn moderation() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/activity" => get(dashboard::moderation::activity_log::activity_log), name = "server_activity",
        "/dashboard/{guild_id}/forms" => get(dashboard::moderation::custom_forms::custom_forms), name = "server_forms",
        "/dashboard/{guild_id}/forms/builder/{form}" => get(dashboard::moderation::custom_forms::builder::builder), name = "server_form_builder",
        "/dashboard/{guild_id}/forms/{form}/responses" => get(dashboard::moderation::custom_forms::responses::responses), name = "server_form_responses",
        "/dashboard/{guild_id}/forms/{form}/responses/{tab}" => get(dashboard::moderation::custom_forms::responses::responses), name = "server_form_responses_tab",
        "/dashboard/{guild_id}/forms/{form}/responses.csv" => get(dashboard::moderation::custom_forms::responses::export_responses), name = "server_form_responses_export",
        "/dashboard/{guild_id}/events" => get(dashboard::moderation::server_events::events), name = "server_events",
        "/dashboard/{guild_id}/events/edit/{event_id}" => get(dashboard::moderation::event_editor::event_editor), name = "server_event_editor",
        "/dashboard/{guild_id}/events/control/{event_id}" => get(dashboard::moderation::event_control::event_control), name = "server_event_control",
        "/dashboard/{guild_id}/members" => get(dashboard::moderation::member_list::members), name = "server_members",
        "/dashboard/{guild_id}/members/progression.csv" => get(dashboard::moderation::member_list::export_progression), name = "server_progression_export",
        "/dashboard/{guild_id}/members/{user_id}" => get(dashboard::moderation::member_sheet::member_sheet), name = "server_member_sheet",
        "/dashboard/{guild_id}/members/{user_id}/case" => get(dashboard::moderation::member_case::member_case), name = "server_member_case",
        "/dashboard/{guild_id}/members/{user_id}/case/{tab}" => get(dashboard::moderation::member_case::member_case), name = "server_member_case_tab",
        "/dashboard/{guild_id}/invitations" => get(dashboard::moderation::invitations::invitations), name = "server_invitations",
        "/dashboard/{guild_id}/invitations/{tab}" => get(dashboard::moderation::invitations::invitations), name = "server_invitations_tab",
        "/dashboard/{guild_id}/message-search" => get(dashboard::moderation::message_search::message_search), name = "server_message_search",
        "/dashboard/{guild_id}/message-search/{tab}" => get(dashboard::moderation::message_search::message_search), name = "server_message_search_tab",
        "/dashboard/{guild_id}/logs" => get(dashboard::moderation::discord_logs::discord_logs), name = "server_logs",
        "/dashboard/{guild_id}/logs/{tab}" => get(dashboard::moderation::discord_logs::discord_logs), name = "server_logs_tab",
    }
}
