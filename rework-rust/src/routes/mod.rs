//! The application's routes, all brought together: each crate of a module or of a page
//! declares its own, in its `routes.rs`. Here are those of none of them. Each one is
//! named, so templates link to it with `{% link "name" %}` instead of writing the path.
//!
//! A route rewritten in Rust is declared by its own path: it wins over
//! `/api/{*path}`, which hands the others to the TypeScript bot. Both write to
//! the same database. The dashboard and the bot's pages come after them all
//! (`left_to_bot`).
//!
//! `urlpatterns!` goes one level deeper for each route, and Rust allows 128 levels: a
//! `routes.rs` that nears a hundred routes is split.
mod left_to_bot;
mod sign_in;

use runique::prelude::*;

/// `/api`: what the dashboard reads and writes.
fn of_modules() -> Vec<Routes> {
    vec![
        administration_analytics::routes(),
        administration_communication::routes(),
        administration_moderation::routes(),
        administration_servers::routes(),
        administration_supervision::routes(),
        guild_absences::routes(),
        guild_analytics::routes(),
        guild_automod::routes(),
        guild_backups::routes(),
        guild_billing::routes(),
        guild_birthdays::routes(),
        guild_confessions::routes(),
        guild_bot_migration::routes(),
        guild_campaigns::routes(),
        guild_channels::routes(),
        guild_clans::routes(),
        guild_community_site::routes(),
        guild_core::routes(),
        guild_custom_domains::routes(),
        guild_custom_forms::routes(),
        guild_discord_logs::routes(),
        guild_doing_lists::routes(),
        guild_drops::routes(),
        guild_economy::routes(),
        guild_embed_builder::routes(),
        guild_events::routes(),
        guild_full_state::routes(),
        guild_fun::routes(),
        guild_giveaways::routes(),
        guild_home::routes(),
        guild_leveling::routes(),
        guild_lotteries::routes(),
        guild_mcp_keys::routes(),
        guild_members::routes(),
        guild_message_logs::routes(),
        guild_moderation::routes(),
        guild_news::routes(),
        guild_onboarding::routes(),
        guild_outgoing_webhooks::routes(),
        guild_planning_reminders::routes(),
        guild_preferences::routes(),
        guild_prestige::routes(),
        guild_public_pages::routes(),
        guild_quests::routes(),
        guild_raid_protection::routes(),
        guild_reaction_roles::routes(),
        guild_recruitment::routes(),
        guild_recruitment_forms::routes(),
        guild_reputation::routes(),
        guild_sanction_evidence::routes(),
        guild_scheduled_tasks::routes(),
        guild_server_template::routes(),
        guild_settings::routes(),
        guild_setup::routes(),
        guild_simulation::routes(),
        guild_social_follows::routes(),
        guild_staff::routes(),
        guild_staff_server::routes(),
        guild_starboard::routes(),
        guild_suggestions::routes(),
        guild_tickets::routes(),
        guild_tournaments::routes(),
        guild_tutoring::routes(),
        guild_update_channel::routes(),
        guild_welcome::routes(),
        guild_welcome_experiments::routes(),
        guild_wellbeing::routes(),
        guild_workflows::routes(),
        kotbo_updates::routes(),
        member_notifications::routes(),
    ]
}

/// The pages written with Tera, in `templates/`: the first of the alphabet, then the
/// others.
fn first_pages() -> Vec<Routes> {
    vec![
        administration_frame::routes(),
        dashboard_frame::routes(),
        page_activity_log::routes(),
        page_administration_analytics::routes(),
        page_administration_communication::routes(),
        page_administration_moderation::routes(),
        page_administration_overview::routes(),
        page_administration_servers::routes(),
        page_administration_supervision::routes(),
        page_aegis::routes(),
        page_ai_connection::routes(),
        page_alert_settings::routes(),
        page_anti_raid::routes(),
        page_archipelago::routes(),
        page_automod_filters::routes(),
        page_automod_simulator::routes(),
        page_banners::routes(),
        page_behavioral_filter::routes(),
        page_billing::routes(),
        page_birthdays::routes(),
        page_confessions::routes(),
        page_bot_identity::routes(),
        page_bot_migration::routes(),
        page_channel_health::routes(),
        page_channel_names::routes(),
        page_channels_management::routes(),
        page_clans::routes(),
        page_command_access::routes(),
        page_custom_forms::routes(),
        page_discord_logs::routes(),
        page_doing_lists::routes(),
        page_double_accounts::routes(),
        page_drops::routes(),
        page_embed_builder::routes(),
        page_emoji_bans::routes(),
        page_event_control::routes(),
        page_event_editor::routes(),
        page_forms_demo::routes(),
        page_game_channels::routes(),
        page_giveaways::routes(),
        page_home::routes(),
        page_invitations::routes(),
        page_kotbo_updates::routes(),
        page_linked_channels::routes(),
        page_log_settings::routes(),
        page_lotteries::routes(),
    ]
}

fn last_pages() -> Vec<Routes> {
    vec![
        page_management_center::routes(),
        page_marketplace::routes(),
        page_member_and_staff::routes(),
        page_member_levels::routes(),
        page_member_list::routes(),
        page_member_sheet::routes(),
        page_member_space::routes(),
        page_message_campaigns::routes(),
        page_message_search::routes(),
        page_modules::routes(),
        page_my_wrapped::routes(),
        page_news::routes(),
        page_nickname_moderation::routes(),
        page_notifications::routes(),
        page_onboarding::routes(),
        page_outgoing_webhooks::routes(),
        page_overview::routes(),
        page_planning::routes(),
        page_posters::routes(),
        page_prestige::routes(),
        page_profile::routes(),
        page_public_pages::routes(),
        page_public_profile::routes(),
        page_quests::routes(),
        page_reaction_roles::routes(),
        page_recruitment::routes(),
        page_regulation::routes(),
        page_reputation::routes(),
        page_role_colors::routes(),
        page_role_sheet::routes(),
        page_rpg::routes(),
        page_sanctions::routes(),
        page_scheduled_tasks::routes(),
        page_seasons::routes(),
        page_security_setup::routes(),
        page_server_analytics::routes(),
        page_server_backups::routes(),
        page_server_economy::routes(),
        page_server_events::routes(),
        page_server_filters::routes(),
        page_server_network::routes(),
        page_server_public_pages::routes(),
        page_server_pulse::routes(),
        page_server_setup::routes(),
        page_shop::routes(),
        page_site::routes(),
        page_social_networks::routes(),
        page_staff_evaluations::routes(),
        page_staff_servers::routes(),
        page_starboard::routes(),
        page_stickers::routes(),
        page_studio::routes(),
        page_suggestions::routes(),
        page_tag_automod::routes(),
        page_ticket_reviews::routes(),
        page_tickets::routes(),
        page_tournaments::routes(),
        page_transcripts::routes(),
        page_tutoring::routes(),
        page_user_settings::routes(),
        page_welcome_messages::routes(),
        page_wellbeing::routes(),
        page_workflows::routes(),
        server_analytics_channels::routes(),
        server_analytics_server_sheet::routes(),
    ]
}

pub fn routes() -> Routes {
    let own = health::routes()
        .merge(public::routes())
        .merge(sign_in::routes());
    of_modules()
        .into_iter()
        .chain(first_pages())
        .chain(last_pages())
        .fold(own, |all, more| all.merge(more))
        .merge(left_to_bot::routes())
}
