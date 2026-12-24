//! The pages written with Tera, in `templates/`.
use crate::pages::{
    administration, components, dashboard, evidence_file, forms_demo, login, member_space,
    my_servers, my_wrapped, not_found::instead_of_nothing, public_pages, public_profile, shop,
};
use runique::{
    axum::{handler::Handler, middleware::from_fn, routing::MethodRouter},
    prelude::*,
};

/// The route of a page: what it doesn't find is said by `pages/not_found.html`.
pub(super) fn page<H, T>(handler: H) -> MethodRouter
where
    H: Handler<T, ()>,
    T: 'static,
{
    get(handler).layer(from_fn(instead_of_nothing))
}

pub fn routes() -> Routes {
    outside_dashboard()
        .merge(in_dashboard())
        .merge(onboarding())
        .merge(analytics())
        .merge(moderation())
        .merge(of_servers())
        .merge(console())
}

/// The pages without the dashboard's menu. Apart from the others: the macro
/// goes one level deeper for each route.
fn outside_dashboard() -> Routes {
    urlpatterns! {
        "/boutique/{guild_id}" => page(shop::shop_page), name = "shop",
        "/login" => page(login::login), name = "login_page",
        "/palette" => page(dashboard::layout::command_palette::without_server), name = "command_palette",
        "/me" => page(member_space::member_space), name = "member_space_page",
        "/servers" => page(my_servers::my_servers), name = "my_servers_page",
        "/sanction-evidence/{file_id}" => page(evidence_file::evidence_file), name = "sanction_evidence_page",
        "/profile/{user_id}" => page(public_profile::public_profile), name = "public_profile_page",
        "/form/{form_id}" => page(public_pages::form::public_form), name = "public_form_page",
        "/appeal/{guild_id}" => page(public_pages::appeal::public_appeal), name = "public_appeal_page",
        "/transcripts/{transcript_id}" => page(public_pages::transcript::transcript), name = "transcript_page",
        "/support/track/{token}" => page(public_pages::support::tracked_ticket), name = "support_ticket_page",
        "/support/{guild_id}" => page(public_pages::support::new_ticket), name = "support_page",
        "/verify/{guild_id}/{token}" => page(public_pages::verification::verification), name = "verification_page",
        "/verify" => page(public_pages::verification::verification_refused), name = "verification_refused_page",
        "/wrapped" => page(my_wrapped::my_wrapped), name = "my_wrapped_page",
        "/w/s/{guild_id}" => page(public_pages::wrapped::server_wrapped), name = "server_wrapped_page",
        "/w/{token}" => page(public_pages::wrapped::shared_wrapped), name = "shared_wrapped_page",
    }
}

/// The setup of a server, without the dashboard's menu. Nothing leads to this address:
/// it loses its `/preview` once every step is written, and `old_dashboard_addresses.rs`
/// its `/onboarding`.
fn onboarding() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/onboarding/preview" => page(dashboard::onboarding::onboarding), name = "server_onboarding_page",
    }
}

/// What a server shows anyone, under its own address: each page answers 404 to
/// what isn't the id of a server.
fn of_servers() -> Routes {
    use public_pages::server;

    urlpatterns! {
        "/{guild_id}/news" => page(server::news::news), name = "public_news_page",
        "/{guild_id}/leveling/classement" => page(server::leveling::leveling), name = "public_leveling_page",
        "/{guild_id}/leveling/classement/{user_id}" => page(server::leveling::leveling), name = "public_leveling_member_page",
        "/{guild_id}/prestige/classement" => page(server::prestige::prestige), name = "public_prestige_page",
        "/{guild_id}/leveling/clan" => page(server::clans::war::clan), name = "public_leveling_clan_page",
        "/{guild_id}/clan" => page(server::clans::war::clan), name = "public_clan_page",
        "/{guild_id}/rpg" => page(server::clans::rpg::quests_and_raid), name = "public_rpg_page",
        "/{guild_id}/clan-rpg" => page(server::clans::board::board), name = "public_clan_board_page",
        "/{guild_id}/giveaways" => page(server::giveaways::giveaways), name = "public_giveaways_page",
        "/{guild_id}/giveaways/{giveaway_id}" => page(server::giveaways::giveaways), name = "public_giveaway_page",
        "/{guild_id}/lotteries" => page(server::lotteries::lotteries), name = "public_lotteries_page",
        "/{guild_id}/lotteries/{lottery_id}" => page(server::lotteries::lotteries), name = "public_lottery_page",
        "/{guild_id}/tournaments/{event_id}" => page(server::events::tournament::tournament), name = "public_event_tournament_page",
        "/{guild_id}/brackets/{tournament_id}" => page(server::bracket::bracket), name = "public_bracket_page",
        "/{guild_id}/quiz/{event_id}" => page(server::events::quiz::quiz), name = "public_quiz_page",
        "/{guild_id}/quiz/{event_id}/presentation" => page(server::events::quiz::presentation), name = "public_quiz_presentation_page",
    }
}

/// The console of those who administer the bot. What none of its pages answers
/// is told there is nothing there, never handed to the Svelte dashboard.
fn console() -> Routes {
    urlpatterns! {
        "/admin" => page(administration::overview::overview), name = "administration_page",
        "/admin/activation" => page(administration::activation::activation), name = "administration_activation_page",
        "/admin/activity" => page(administration::activity::activity), name = "administration_activity_page",
        "/admin/audit" => page(administration::audit::audit), name = "administration_audit_page",
        "/admin/feedback" => page(administration::feedback::feedback), name = "administration_feedback_page",
        "/admin/instances" => page(administration::instances::instances), name = "administration_instances_page",
        "/admin/security" => page(administration::security::security), name = "administration_security_page",
        "/admin/servers" => page(administration::servers::servers), name = "administration_servers_page",
        "/admin/support-server" => page(administration::support_server::support_server), name = "administration_support_server_page",
        "/admin/whitelabel" => page(administration::whitelabel::whitelabel), name = "administration_whitelabel_page",
        "/admin/wrapped" => page(administration::wrapped::wrapped), name = "administration_wrapped_page",
        "/admin/achievements" => page(administration::achievements::achievements), name = "administration_achievements_page",
        "/admin/ai" => page(administration::ai_supervision::ai_supervision), name = "administration_ai_page",
        "/admin/analytics" => page(administration::analytics::analytics), name = "administration_analytics_page",
        "/admin/analytics/{view}" => page(administration::analytics::analytics_view), name = "administration_analytics_view_page",
        "/admin/billing" => page(administration::billing::billing), name = "administration_billing_page",
        "/admin/broadcast" => page(administration::broadcast::broadcast), name = "administration_broadcast_page",
        "/admin/config" => page(administration::configuration::configuration), name = "administration_configuration_page",
        "/admin/content" => page(administration::banned_words::banned_words), name = "administration_content_page",
        "/admin/feature-pages" => page(administration::feature_pages::feature_pages), name = "administration_feature_pages_page",
        "/admin/gdpr" => page(administration::gdpr_export::gdpr_export), name = "administration_gdpr_page",
        "/admin/linked-accounts" => page(administration::linked_accounts::linked_accounts), name = "administration_linked_accounts_page",
        "/admin/messages" => page(administration::message_search::message_search), name = "administration_messages_page",
        "/admin/performance" => page(administration::performance::performance), name = "administration_performance_page",
        "/admin/shards" => page(administration::shards::shards), name = "administration_shards_page",
        "/admin/sites" => page(administration::community_sites::community_sites), name = "administration_sites_page",
        "/admin/users" => page(administration::user_search::user_search), name = "administration_users_page",
        "/admin/servers/{guild_id}" => page(administration::server_sheet::server_sheet), name = "administration_server_page",
        "/admin/modules" => get(administration::not_found::former_modules), name = "administration_former_modules",
        "/admin/" => get(administration::not_found::not_found), name = "administration_home_with_slash",
        "/admin/{*path}" => get(administration::not_found::not_found), name = "administration_not_found",
    }
}

fn in_dashboard() -> Routes {
    urlpatterns! {
        "/dashboard" => page(dashboard::first_server), name = "first_server",
        "/dashboard/{guild_id}" => page(dashboard::general::home::home), name = "server_home",
        "/dashboard/{guild_id}/palette" => page(dashboard::layout::command_palette::of_server), name = "server_command_palette",
        "/dashboard/{guild_id}/notifications" => page(dashboard::general::notifications::notifications), name = "server_notifications",
        "/dashboard/{guild_id}/userSettings" => page(dashboard::general::user_settings::user_settings), name = "server_user_settings",
        "/dashboard/{guild_id}/userSettings/{tab}" => page(dashboard::general::user_settings::user_settings), name = "server_user_settings_tab",
        "/dashboard/{guild_id}/profile" => page(dashboard::general::profile::profile), name = "server_profile",
        "/dashboard/{guild_id}/profile/{first}" => page(dashboard::general::profile::profile), name = "server_profile_first",
        "/dashboard/{guild_id}/profile/{first}/{second}" => page(dashboard::general::profile::profile), name = "server_profile_second",
        "/dashboard/{guild_id}/doing-lists" => page(dashboard::staff::doing_lists::doing_lists), name = "server_doing_lists",
        "/dashboard/{guild_id}/doing-lists/{list_id}" => page(dashboard::staff::doing_lists::doing_lists), name = "server_doing_list",
        "/dashboard/{guild_id}/planning" => page(dashboard::staff::planning::planning), name = "server_planning",
        "/dashboard/{guild_id}/planning/{tab}" => page(dashboard::staff::planning::planning), name = "server_planning_tab",
        "/dashboard/{guild_id}/evaluations" => page(dashboard::staff::staff_evaluations::evaluations), name = "server_evaluations",
        "/dashboard/{guild_id}/staff-management" => page(dashboard::staff::staff_management::staff_management), name = "server_staff_management",
        "/dashboard/{guild_id}/staff-management/{tab}" => page(dashboard::staff::staff_management::staff_management), name = "server_staff_management_tab",
        "/dashboard/{guild_id}/tickets" => page(dashboard::staff::tickets::tickets), name = "server_tickets",
        "/dashboard/{guild_id}/tickets/{tab}" => page(dashboard::staff::tickets::tickets), name = "server_tickets_tab",
        "/dashboard/{guild_id}/recruitment" => page(dashboard::staff::recruitment::recruitment), name = "server_recruitment",
        "/dashboard/{guild_id}/recruitment/candidatures.csv" => page(dashboard::staff::recruitment::export::csv), name = "server_recruitment_csv",
        "/dashboard/{guild_id}/recruitment/candidatures.json" => page(dashboard::staff::recruitment::export::json), name = "server_recruitment_json",
        "/dashboard/{guild_id}/tutoring" => page(dashboard::staff::tutoring::tutoring), name = "server_tutoring",
        "/dashboard/{guild_id}/tutoring/{view}" => page(dashboard::staff::tutoring::tutoring), name = "server_tutoring_view",
        "/dashboard/{guild_id}/wellbeing" => page(dashboard::staff::wellbeing::wellbeing), name = "server_wellbeing",
        "/dashboard/{guild_id}/alerts" => page(dashboard::configuration::alert_settings::alert_settings), name = "server_alerts",
        "/dashboard/{guild_id}/backups" => page(dashboard::configuration::server_backups::backups), name = "server_backups",
        "/dashboard/{guild_id}/billing" => page(dashboard::configuration::billing::billing), name = "server_billing",
        "/dashboard/{guild_id}/fun" => page(dashboard::community::game_channels::fun), name = "server_fun",
        "/dashboard/{guild_id}/fun/{tab}" => page(dashboard::community::game_channels::fun), name = "server_fun_tab",
        "/dashboard/{guild_id}/birthdays" => page(dashboard::community::birthdays::birthdays), name = "server_birthdays",
        "/dashboard/{guild_id}/birthdays/{tab}" => page(dashboard::community::birthdays::birthdays), name = "server_birthdays_tab",
        "/dashboard/{guild_id}/giveaways" => page(dashboard::community::giveaways::giveaways), name = "server_giveaways",
        "/dashboard/{guild_id}/giveaways/{tab}" => page(dashboard::community::giveaways::giveaways), name = "server_giveaways_tab",
        "/dashboard/{guild_id}/economy" => page(dashboard::economy::server_economy::economy), name = "server_economy",
        "/dashboard/{guild_id}/economy-setup" => page(dashboard::economy::server_economy::quick_setup::quick_setup), name = "server_economy_setup",
        "/dashboard/{guild_id}/economy/{tab}" => page(dashboard::economy::server_economy::economy), name = "server_economy_tab",
        "/dashboard/{guild_id}/leveling" => page(dashboard::leveling::member_levels::member_levels), name = "server_leveling",
        "/dashboard/{guild_id}/leveling/{tab}" => page(dashboard::leveling::member_levels::member_levels), name = "server_leveling_tab",
        "/dashboard/{guild_id}/clans" => page(dashboard::leveling::clans::clans), name = "server_clans",
        "/dashboard/{guild_id}/clans/{tab}" => page(dashboard::leveling::clans::clans), name = "server_clans_tab",
        "/dashboard/{guild_id}/prestige" => page(dashboard::leveling::prestige::prestige), name = "server_prestige",
        "/dashboard/{guild_id}/prestige/{tab}" => page(dashboard::leveling::prestige::prestige), name = "server_prestige_tab",
        "/dashboard/{guild_id}/marketplace" => page(dashboard::economy::marketplace::marketplace), name = "server_marketplace",
        "/dashboard/{guild_id}/marketplace/{tab}" => page(dashboard::economy::marketplace::marketplace), name = "server_marketplace_tab",
        "/dashboard/{guild_id}/mcp-settings" => page(dashboard::configuration::ai_connection::mcp_settings), name = "server_mcp_settings",
        "/dashboard/{guild_id}/migration" => page(dashboard::configuration::bot_migration::migration), name = "server_migration",
        "/dashboard/{guild_id}/modules" => page(dashboard::configuration::modules::modules), name = "server_modules",
        "/dashboard/{guild_id}/automations" => page(dashboard::configuration::modules::modules), name = "server_automations",
        "/dashboard/{guild_id}/partnerships" => page(dashboard::general::retired_feature::partnerships), name = "server_partnerships",
        "/dashboard/{guild_id}/partnerships/{*rest}" => page(dashboard::general::retired_feature::partnerships), name = "server_partnerships_rest",
        "/dashboard/{guild_id}/daily-algo" => page(dashboard::general::retired_feature::daily_algo), name = "server_daily_algo",
        "/dashboard/{guild_id}/daily-algo/{*rest}" => page(dashboard::general::retired_feature::daily_algo), name = "server_daily_algo_rest",
        "/dashboard/{guild_id}/channel-health" => page(dashboard::configuration::channel_health::channel_health), name = "server_channel_health",
        "/dashboard/{guild_id}/channel-health/{tab}" => page(dashboard::configuration::channel_health::channel_health).post(dashboard::configuration::channel_health::save_settings), name = "server_channel_health_tab",
        "/dashboard/{guild_id}/channels-management" => page(dashboard::configuration::channels_management::channels_management), name = "server_channels",
        "/dashboard/{guild_id}/channels-management/{tab}" => page(dashboard::configuration::channels_management::channels_management), name = "server_channels_tab",
        "/dashboard/{guild_id}/network" => page(dashboard::integrations::server_network::network), name = "server_network",
        "/dashboard/{guild_id}/public-pages" => page(dashboard::configuration::public_pages::public_pages), name = "server_public_pages",
        "/dashboard/{guild_id}/management" => page(dashboard::configuration::management_center::management_center), name = "server_management",
        "/dashboard/{guild_id}/management/{section}" => page(dashboard::configuration::management_center::management_center), name = "server_management_section",
        "/dashboard/{guild_id}/setup" => page(dashboard::general::server_setup::setup), name = "server_setup",
        "/dashboard/{guild_id}/quests" => page(dashboard::economy::quests::quests), name = "server_quests",
        "/dashboard/{guild_id}/rpg" => page(dashboard::economy::rpg::rpg), name = "server_rpg",
        "/dashboard/{guild_id}/rpg/{tab}" => page(dashboard::economy::rpg::rpg), name = "server_rpg_tab",
        "/dashboard/{guild_id}/schedules" => page(dashboard::configuration::scheduled_tasks::schedules), name = "server_schedules",
        "/dashboard/{guild_id}/embed-builder" => page(dashboard::communication::embed_builder::embed_builder), name = "server_embed_builder",
        "/dashboard/{guild_id}/news" => page(dashboard::communication::news::news), name = "server_news",
        "/dashboard/{guild_id}/news/{tab}" => page(dashboard::communication::news::news), name = "server_news_tab",
        "/dashboard/{guild_id}/social-networks" => page(dashboard::communication::social_networks::social_networks), name = "server_social_networks",
        "/dashboard/{guild_id}/social-networks/{tab}" => page(dashboard::communication::social_networks::social_networks), name = "server_social_networks_tab",
        "/dashboard/{guild_id}/regulation" => page(dashboard::communication::regulation::regulation), name = "server_regulation",
        "/dashboard/{guild_id}/regulation/{tab}" => page(dashboard::communication::regulation::regulation), name = "server_regulation_tab",
        "/dashboard/{guild_id}/announcement" => page(dashboard::communication::welcome_messages::announcement), name = "server_announcement",
        "/dashboard/{guild_id}/announcement/{tab}" => page(dashboard::communication::welcome_messages::announcement), name = "server_announcement_tab",
        "/dashboard/{guild_id}/welcome" => page(dashboard::communication::welcome_messages::welcome), name = "server_welcome",
        "/dashboard/{guild_id}/welcome/{tab}" => page(dashboard::communication::welcome_messages::welcome), name = "server_welcome_tab",
        "/dashboard/{guild_id}/campaigns" => page(dashboard::communication::message_campaigns::campaigns), name = "server_campaigns",
        "/dashboard/{guild_id}/channel-links" => page(dashboard::integrations::linked_channels::linked_channels), name = "server_channel_links",
        "/dashboard/{guild_id}/command-access" => page(dashboard::configuration::command_access::command_access), name = "server_command_access",
        "/dashboard/{guild_id}/custom-bot" => page(dashboard::configuration::bot_identity::custom_bot), name = "server_custom_bot",
        "/dashboard/{guild_id}/lotteries" => page(dashboard::economy::lotteries::lotteries), name = "server_lotteries",
        "/dashboard/{guild_id}/seasons" => page(dashboard::leveling::seasons::seasons), name = "server_seasons",
        "/dashboard/{guild_id}/drops" => page(dashboard::leveling::drops::drops), name = "server_drops",
        "/dashboard/{guild_id}/staff-server" => page(dashboard::integrations::staff_servers::staff_server), name = "server_staff_server",
        "/dashboard/{guild_id}/webhooks" => page(dashboard::integrations::outgoing_webhooks::webhooks), name = "server_webhooks",
        "/dashboard/{guild_id}/ticket-reviews" => page(dashboard::general::ticket_reviews::ticket_reviews), name = "server_ticket_reviews",
        "/dashboard/{guild_id}/reputation" => page(dashboard::community::reputation::reputation), name = "server_reputation",
        "/dashboard/{guild_id}/reputation/{tab}" => page(dashboard::community::reputation::reputation), name = "server_reputation_tab",
        "/dashboard/{guild_id}/reaction-roles" => page(dashboard::community::reaction_roles::reaction_roles), name = "server_reaction_roles",
        "/dashboard/{guild_id}/starboard" => page(dashboard::community::starboard::starboard), name = "server_starboard",
        "/dashboard/{guild_id}/starboard/{tab}" => page(dashboard::community::starboard::starboard), name = "server_starboard_tab",
        "/dashboard/{guild_id}/triggers" => page(dashboard::community::workflows::workflows), name = "server_triggers",
        "/dashboard/{guild_id}/workflows" => page(dashboard::community::workflows::workflows), name = "server_workflows",
        "/dashboard/{guild_id}/site" => page(dashboard::community::site::site), name = "server_site",
        "/dashboard/{guild_id}/site/edit/{page_id}" => page(dashboard::community::site::page_editor::page_editor), name = "server_site_page_editor",
        "/dashboard/{guild_id}/site/{tab}" => page(dashboard::community::site::site), name = "server_site_tab",
        "/dashboard/{guild_id}/suggestions" => page(dashboard::community::suggestions::suggestions), name = "server_suggestions",
        "/dashboard/{guild_id}/suggestions/{tab}" => page(dashboard::community::suggestions::suggestions), name = "server_suggestions_tab",
        "/dashboard/{guild_id}/tournaments" => page(dashboard::community::tournaments::tournaments), name = "server_tournaments",
        "/dashboard/{guild_id}/tournaments/studio" => page(dashboard::community::tournaments::studio_format), name = "server_tournaments_studio",
        "/dashboard/{guild_id}/updates" => page(dashboard::general::kotbo_updates::updates), name = "server_updates",
        "/dev/components" => page(components::components_page), name = "components",
        "/dev/formulaires" => page(forms_demo::forms_page), name = "forms_demo",
    }
}

/// The figures of the server and the sheets they lead to:
/// `pages/dashboard/general/server_analytics/`.
fn analytics() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/analytics" => page(dashboard::general::server_analytics::analytics), name = "server_analytics",
        "/dashboard/{guild_id}/analytics/{tab}" => page(dashboard::general::server_analytics::analytics), name = "server_analytics_tab",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}" => page(dashboard::general::server_analytics::channel_sheet::channel_sheet), name = "server_channel_sheet",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}/{tab}" => page(dashboard::general::server_analytics::channel_sheet::channel_sheet), name = "server_channel_sheet_tab",
        "/dashboard/{guild_id}/analytics/categories/{category_id}" => page(dashboard::general::server_analytics::category_sheet::category_sheet), name = "server_category_sheet",
        "/dashboard/{guild_id}/analytics/categories/{category_id}/{tab}" => page(dashboard::general::server_analytics::category_sheet::category_sheet), name = "server_category_sheet_tab",
        "/dashboard/{guild_id}/analytics/servers/{server_id}" => page(dashboard::general::server_analytics::server_sheet::server_sheet), name = "server_other_server_sheet",
        "/dashboard/{guild_id}/analytics/servers/{server_id}/{tab}" => page(dashboard::general::server_analytics::server_sheet::server_sheet), name = "server_other_server_sheet_tab",
        "/dashboard/{guild_id}/pulse" => page(dashboard::general::server_pulse::pulse), name = "server_pulse",
        "/dashboard/{guild_id}/pulse/{tab}" => page(dashboard::general::server_pulse::pulse), name = "server_pulse_tab",
    }
}

/// The members, what they wrote and what happened: `pages/dashboard/moderation/`.
fn moderation() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/activity" => page(dashboard::moderation::activity_log::activity_log), name = "server_activity",
        "/dashboard/{guild_id}/forms" => page(dashboard::moderation::custom_forms::custom_forms), name = "server_forms",
        "/dashboard/{guild_id}/forms/builder/{form}" => page(dashboard::moderation::custom_forms::builder::builder), name = "server_form_builder",
        "/dashboard/{guild_id}/forms/{form}/responses" => page(dashboard::moderation::custom_forms::responses::responses), name = "server_form_responses",
        "/dashboard/{guild_id}/forms/{form}/responses/{tab}" => page(dashboard::moderation::custom_forms::responses::responses), name = "server_form_responses_tab",
        "/dashboard/{guild_id}/forms/{form}/responses.csv" => page(dashboard::moderation::custom_forms::responses::export_responses), name = "server_form_responses_export",
        "/dashboard/{guild_id}/events" => page(dashboard::moderation::server_events::events), name = "server_events",
        "/dashboard/{guild_id}/events/edit/{event_id}" => page(dashboard::moderation::event_editor::event_editor), name = "server_event_editor",
        "/dashboard/{guild_id}/events/control/{event_id}" => page(dashboard::moderation::event_control::event_control), name = "server_event_control",
        "/dashboard/{guild_id}/members" => page(dashboard::moderation::member_list::members), name = "server_members",
        "/dashboard/{guild_id}/members/progression.csv" => page(dashboard::moderation::member_list::export_progression), name = "server_progression_export",
        "/dashboard/{guild_id}/members/{user_id}" => page(dashboard::moderation::member_sheet::member_sheet), name = "server_member_sheet",
        "/dashboard/{guild_id}/members/{user_id}/case" => page(dashboard::moderation::member_case::member_case), name = "server_member_case",
        "/dashboard/{guild_id}/members/{user_id}/case/{tab}" => page(dashboard::moderation::member_case::member_case), name = "server_member_case_tab",
        "/dashboard/{guild_id}/invitations" => page(dashboard::moderation::invitations::invitations), name = "server_invitations",
        "/dashboard/{guild_id}/invitations/{tab}" => page(dashboard::moderation::invitations::invitations), name = "server_invitations_tab",
        "/dashboard/{guild_id}/message-search" => page(dashboard::moderation::message_search::message_search), name = "server_message_search",
        "/dashboard/{guild_id}/message-search/{tab}" => page(dashboard::moderation::message_search::message_search), name = "server_message_search_tab",
        "/dashboard/{guild_id}/logs" => page(dashboard::moderation::discord_logs::discord_logs), name = "server_logs",
        "/dashboard/{guild_id}/logs/{tab}" => page(dashboard::moderation::discord_logs::discord_logs), name = "server_logs_tab",
    }
}
