//! `/api/dashboard/guilds/{guild_id}`: the server's state, its first setup and its settings.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        analytics, backups, channels, home, language, modules,
        network::{founding, leaving},
        notifications::feature_settings,
        onboarding, preferences,
        preferences::layout_presets,
        public_pages, settings, setup,
        state::state,
        timezone, update_channel,
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}" => get(state), name = "guild",
        "/api/dashboard/guilds/{guild_id}/state" => get(state), name = "guild_state",
        "/api/dashboard/guilds/{guild_id}/onboarding/state" => get(onboarding::read).put(onboarding::write), name = "onboarding_state",
        "/api/dashboard/guilds/{guild_id}/onboarding/complete" => post(onboarding::complete), name = "onboarding_complete",

        // A new language writes the panels left on Discord again: the bot's.
        "/api/dashboard/guilds/{guild_id}/language" => get(language::read).patch(forward_to_bot), name = "language",
        "/api/dashboard/guilds/{guild_id}/timezone" => get(timezone::read).patch(timezone::write), name = "timezone",
        "/api/dashboard/guilds/{guild_id}/channels" => get(channels::list), name = "channels",
        "/api/dashboard/guilds/{guild_id}/settings" => patch(settings::write).put(settings::write), name = "settings",
        "/api/dashboard/guilds/{guild_id}/backups" => get(backups::read).post(forward_to_bot), name = "backups",
        // `backups/import`, which the bot answers, has the shape of a backup's address.
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}" => delete(backups::remove).post(forward_to_bot), name = "backup",
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}/export" => get(backups::export::read), name = "backup_export",

        // Reading the network shows names Discord gives: the bot's.
        "/api/dashboard/guilds/{guild_id}/billing/network/guilds/{target_guild_id}" => delete(leaving::remove), name = "server_network_member",
        "/api/dashboard/guilds/{guild_id}/billing/network" => post(founding::save).get(forward_to_bot), name = "billing_network",

        // `modules/stats`, only read, has the shape of a module's address.
        "/api/dashboard/guilds/{guild_id}/modules/{module_id}" => put(modules::switch::write).get(forward_to_bot), name = "module",
        "/api/dashboard/guilds/{guild_id}/presets" => post(modules::presets::apply), name = "module_presets",

        "/api/dashboard/guilds/{guild_id}/patch-notes" => get(update_channel::read).put(update_channel::write), name = "update_channel",

        "/api/dashboard/guilds/{guild_id}/public-theme" => get(public_pages::theme::read).put(public_pages::theme::write), name = "public_theme",

        "/api/dashboard/guilds/{guild_id}/setup" => get(setup::setup_journey), name = "setup",
        "/api/dashboard/guilds/{guild_id}/user-settings" => get(preferences::read).put(preferences::write), name = "user_settings",
        "/api/dashboard/guilds/{guild_id}/layout-presets" => get(layout_presets::read).post(layout_presets::create), name = "layout_presets",
        "/api/dashboard/guilds/{guild_id}/layout-presets/import" => post(layout_presets::import), name = "layout_preset_import",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}" => delete(layout_presets::remove), name = "layout_preset",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}/share" => post(layout_presets::share), name = "layout_preset_share",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}/apply" => post(layout_presets::apply), name = "layout_preset_apply",
        "/api/dashboard/guilds/{guild_id}/widget" => get(preferences::widget::read), name = "widget",
        "/api/dashboard/guilds/{guild_id}/widget/rotate-token" => post(preferences::widget::renew_token), name = "widget_token",

        "/api/dashboard/guilds/{guild_id}/home-tasks" => get(home::tasks::read), name = "home_tasks",
        "/api/dashboard/guilds/{guild_id}/home-widgets" => get(home::widgets::read), name = "home_widgets",

        "/api/dashboard/guilds/{guild_id}/notifications/features" => get(feature_settings::read), name = "feature_settings",

        "/api/dashboard/guilds/{guild_id}/analytics/views" => get(analytics::saved_views::read).post(analytics::saved_views::save), name = "analytics_views",
        "/api/dashboard/guilds/{guild_id}/analytics/views/{id}" => delete(analytics::saved_views::remove), name = "analytics_view",
        // The bot lists the notes: it puts Discord names on them.
        "/api/dashboard/guilds/{guild_id}/analytics/annotations" => post(analytics::annotations::add).get(analytics::annotations::read), name = "analytics_annotations",
        "/api/dashboard/guilds/{guild_id}/analytics/annotations/{id}" => delete(analytics::annotations::remove), name = "analytics_annotation",
        "/api/dashboard/guilds/{guild_id}/analytics/alerts" => get(analytics::alerts::read).post(analytics::alerts::add), name = "analytics_alerts",
        "/api/dashboard/guilds/{guild_id}/analytics/alerts/{id}" => put(analytics::alerts::change).delete(analytics::alerts::remove), name = "analytics_alert",
        // `reports/{id}/test`, which sends one now, stays with the bot.
        "/api/dashboard/guilds/{guild_id}/analytics/reports" => get(analytics::report_schedules::read).post(analytics::report_schedules::add), name = "analytics_reports",
        "/api/dashboard/guilds/{guild_id}/analytics/reports/{id}" => put(analytics::report_schedules::change).delete(analytics::report_schedules::remove), name = "analytics_report",
        // The statistics that need every member at once, with their roles or their status, stay with the bot.
        "/api/dashboard/guilds/{guild_id}/analytics/heatmap" => get(analytics::activity_heatmap::read), name = "analytics_heatmap",
        "/api/dashboard/guilds/{guild_id}/analytics/weekly-comparison" => get(analytics::period_comparison::read), name = "analytics_period_comparison",
        "/api/dashboard/guilds/{guild_id}/analytics/growth-retention" => get(analytics::growth_and_retention::read), name = "analytics_growth",
        "/api/dashboard/guilds/{guild_id}/analytics/members" => get(analytics::member_activity::read_one), name = "analytics_member",
        "/api/dashboard/guilds/{guild_id}/analytics/correlation" => get(analytics::member_activity::read_all), name = "analytics_correlation",
        "/api/dashboard/guilds/{guild_id}/analytics/insights/words" => get(analytics::rising_words::read), name = "analytics_rising_words",
        "/api/dashboard/guilds/{guild_id}/analytics/advanced" => get(analytics::advanced::read), name = "analytics_advanced",
        "/api/dashboard/guilds/{guild_id}/analytics/activity/hourly" => get(analytics::activity_by_hour::read), name = "analytics_by_hour",
        "/api/dashboard/guilds/{guild_id}/analytics/activity/rankings" => get(analytics::activity_rankings::read), name = "analytics_rankings",
        "/api/dashboard/guilds/{guild_id}/analytics/activity/breakdown" => get(analytics::activity_breakdown::read), name = "analytics_breakdown",
        "/api/dashboard/guilds/{guild_id}/analytics/audience/engagement" => get(analytics::engagement::read), name = "analytics_engagement",
        "/api/dashboard/guilds/{guild_id}/analytics/audience/cohorts" => get(analytics::newcomer_cohorts::read), name = "analytics_cohorts",
        "/api/dashboard/guilds/{guild_id}/analytics/conversation/responses" => get(analytics::response_times::read), name = "analytics_response_times",
        "/api/dashboard/guilds/{guild_id}/analytics/conversation/concentration" => get(analytics::concentration::read), name = "analytics_concentration",
        "/api/dashboard/guilds/{guild_id}/analytics/commands/stats" => get(analytics::commands::read), name = "analytics_commands",
        "/api/dashboard/guilds/{guild_id}/analytics/climate" => get(analytics::climate::read), name = "analytics_climate",
        "/api/dashboard/guilds/{guild_id}/analytics/insights/growth" => get(analytics::growth_sources::read), name = "analytics_growth_sources",
        "/api/dashboard/guilds/{guild_id}/analytics/insights/moderation" => get(analytics::moderation_trends::read), name = "analytics_moderation_trends",
        "/api/dashboard/guilds/{guild_id}/analytics/insights/staff" => get(analytics::staff_response::read), name = "analytics_staff_response",
        "/api/dashboard/guilds/{guild_id}/analytics/filters" => get(analytics::filter_choices::read), name = "analytics_filters",
        "/api/dashboard/guilds/{guild_id}/analytics/channel-tree" => get(analytics::channel_tree::read), name = "analytics_channel_tree",
        "/api/dashboard/guilds/{guild_id}/analytics/categories/{category_id}" => get(analytics::category_sheet::read), name = "analytics_category",
        "/api/dashboard/guilds/{guild_id}/analytics/conversation/channel-health" => get(analytics::channel_health::read), name = "analytics_channel_health",
        "/api/dashboard/guilds/{guild_id}/analytics/members/overview" => get(analytics::members_overview::read), name = "analytics_members_overview",
        "/api/dashboard/guilds/{guild_id}/analytics/ask" => post(analytics::questions::count), name = "analytics_questions",
        "/api/dashboard/guilds/{guild_id}/pulse" => get(analytics::pulse::read), name = "pulse",
        "/api/dashboard/guilds/{guild_id}/pulse/refresh" => post(analytics::pulse::refresh), name = "pulse_refresh",
        "/api/dashboard/guilds/{guild_id}/predictions" => get(analytics::predictions::read), name = "predictions",
    }
}
