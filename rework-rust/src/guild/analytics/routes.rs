//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{advanced, predictions, pulse};
use crate::{
    activity::{
        activity_breakdown, activity_by_hour, activity_heatmap, activity_rankings, commands,
        engagement, member_activity, period_comparison,
    },
    channels::{category_sheet, channel_health, channel_tree},
    conversation::{climate, concentration, response_times, rising_words},
    headcount::{
        growth_and_retention, growth_sources, live_counts, members_overview, newcomer_cohorts,
    },
    kept::{alerts, annotations, report_schedules, saved_views},
    reading::{filter_choices, questions},
    team::{moderation_trends, staff_response},
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/members/live-counts" => get(live_counts::read), name = "members_live_counts",
        "/api/dashboard/guilds/{guild_id}/analytics/views" => get(saved_views::read).post(saved_views::save), name = "analytics_views",
        "/api/dashboard/guilds/{guild_id}/analytics/views/{id}" => delete(saved_views::remove), name = "analytics_view",
        // The bot lists the notes: it puts Discord names on them.
        "/api/dashboard/guilds/{guild_id}/analytics/annotations" => post(annotations::add).get(annotations::read), name = "analytics_annotations",
        "/api/dashboard/guilds/{guild_id}/analytics/annotations/{id}" => delete(annotations::remove), name = "analytics_annotation",
        "/api/dashboard/guilds/{guild_id}/analytics/alerts" => get(alerts::read).post(alerts::add), name = "analytics_alerts",
        "/api/dashboard/guilds/{guild_id}/analytics/alerts/{id}" => put(alerts::change).delete(alerts::remove), name = "analytics_alert",
        // `reports/{id}/test`, which sends one now, stays with the bot.
        "/api/dashboard/guilds/{guild_id}/analytics/reports" => get(report_schedules::read).post(report_schedules::add), name = "analytics_reports",
        "/api/dashboard/guilds/{guild_id}/analytics/reports/{id}" => put(report_schedules::change).delete(report_schedules::remove), name = "analytics_report",
        // The statistics that need every member at once, with their roles or their status, stay with the bot.
        "/api/dashboard/guilds/{guild_id}/analytics/heatmap" => get(activity_heatmap::read), name = "analytics_heatmap",
        "/api/dashboard/guilds/{guild_id}/analytics/weekly-comparison" => get(period_comparison::read), name = "analytics_period_comparison",
        "/api/dashboard/guilds/{guild_id}/analytics/growth-retention" => get(growth_and_retention::read), name = "analytics_growth",
        "/api/dashboard/guilds/{guild_id}/analytics/members" => get(member_activity::read_one), name = "analytics_member",
        "/api/dashboard/guilds/{guild_id}/analytics/correlation" => get(member_activity::read_all), name = "analytics_correlation",
        "/api/dashboard/guilds/{guild_id}/analytics/insights/words" => get(rising_words::read), name = "analytics_rising_words",
        "/api/dashboard/guilds/{guild_id}/analytics/advanced" => get(advanced::read), name = "analytics_advanced",
        "/api/dashboard/guilds/{guild_id}/analytics/activity/hourly" => get(activity_by_hour::read), name = "analytics_by_hour",
        "/api/dashboard/guilds/{guild_id}/analytics/activity/rankings" => get(activity_rankings::read), name = "analytics_rankings",
        "/api/dashboard/guilds/{guild_id}/analytics/activity/breakdown" => get(activity_breakdown::read), name = "analytics_breakdown",
        "/api/dashboard/guilds/{guild_id}/analytics/audience/engagement" => get(engagement::read), name = "analytics_engagement",
        "/api/dashboard/guilds/{guild_id}/analytics/audience/cohorts" => get(newcomer_cohorts::read), name = "analytics_cohorts",
        "/api/dashboard/guilds/{guild_id}/analytics/conversation/responses" => get(response_times::read), name = "analytics_response_times",
        "/api/dashboard/guilds/{guild_id}/analytics/conversation/concentration" => get(concentration::read), name = "analytics_concentration",
        "/api/dashboard/guilds/{guild_id}/analytics/commands/stats" => get(commands::read), name = "analytics_commands",
        "/api/dashboard/guilds/{guild_id}/analytics/climate" => get(climate::read), name = "analytics_climate",
        "/api/dashboard/guilds/{guild_id}/analytics/insights/growth" => get(growth_sources::read), name = "analytics_growth_sources",
        "/api/dashboard/guilds/{guild_id}/analytics/insights/moderation" => get(moderation_trends::read), name = "analytics_moderation_trends",
        "/api/dashboard/guilds/{guild_id}/analytics/insights/staff" => get(staff_response::read), name = "analytics_staff_response",
        "/api/dashboard/guilds/{guild_id}/analytics/filters" => get(filter_choices::read), name = "analytics_filters",
        "/api/dashboard/guilds/{guild_id}/analytics/channel-tree" => get(channel_tree::read), name = "analytics_channel_tree",
        "/api/dashboard/guilds/{guild_id}/analytics/categories/{category_id}" => get(category_sheet::read), name = "analytics_category",
        "/api/dashboard/guilds/{guild_id}/analytics/conversation/channel-health" => get(channel_health::read), name = "analytics_channel_health",
        "/api/dashboard/guilds/{guild_id}/analytics/members/overview" => get(members_overview::read), name = "analytics_members_overview",
        "/api/dashboard/guilds/{guild_id}/analytics/ask" => post(questions::count), name = "analytics_questions",
        "/api/dashboard/guilds/{guild_id}/pulse" => get(pulse::read), name = "pulse",
        "/api/dashboard/guilds/{guild_id}/pulse/refresh" => post(pulse::refresh), name = "pulse_refresh",
        "/api/dashboard/guilds/{guild_id}/predictions" => get(predictions::read), name = "predictions",
    }
}
