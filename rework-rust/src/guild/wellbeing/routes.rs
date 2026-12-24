//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/wellbeing`.
use runique::prelude::*;

use super::status;
use crate::{
    cases::{case_follow_up, case_tasks, network_cases, network_referents},
    oversight::{emergency_accesses, figures, journal_file},
    people::{my_deadlines, profile_changes, profiles, team},
    setup::{alert_preview, customization, customization_changes, help, settings},
};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // Opening a case, and the changes the cell is warned of on Discord, stay with the bot.
        "/api/dashboard/guilds/{guild_id}/wellbeing/status" => get(status::read), name = "wellbeing_status",
        "/api/dashboard/guilds/{guild_id}/wellbeing/config" => get(settings::read).put(forward_to_bot), name = "wellbeing_settings",
        "/api/dashboard/guilds/{guild_id}/wellbeing/customization/sources" => get(customization::read_sources), name = "wellbeing_customization_sources",
        "/api/dashboard/guilds/{guild_id}/wellbeing/customization" => put(customization_changes::save_customization), name = "wellbeing_customization",
        "/api/dashboard/guilds/{guild_id}/wellbeing/customization/import" => post(customization_changes::import), name = "wellbeing_customization_import",
        "/api/dashboard/guilds/{guild_id}/wellbeing/board-columns" => put(customization_changes::write_columns), name = "wellbeing_board_columns",
        "/api/dashboard/guilds/{guild_id}/wellbeing/access-review" => post(settings::confirm_accesses), name = "wellbeing_access_review",
        "/api/dashboard/guilds/{guild_id}/wellbeing/alert-preview" => get(alert_preview::read), name = "wellbeing_alert_preview",
        "/api/dashboard/guilds/{guild_id}/wellbeing/break-glass-logs" => get(emergency_accesses::read), name = "wellbeing_emergency_accesses",
        "/api/dashboard/guilds/{guild_id}/wellbeing/resources" => get(help::read_resources).put(help::write_resources), name = "wellbeing_resources",
        "/api/dashboard/guilds/{guild_id}/wellbeing/signals" => get(help::read_signals), name = "wellbeing_signals",
        "/api/dashboard/guilds/{guild_id}/wellbeing/signals/{signal_id}/dismiss" => post(help::dismiss_signal), name = "wellbeing_signal_dismissal",
        "/api/dashboard/guilds/{guild_id}/wellbeing/report-panel/templates" => get(help::read_panels), name = "wellbeing_report_panels",
        "/api/dashboard/guilds/{guild_id}/wellbeing/profiles" => get(profiles::read), name = "wellbeing_profiles",
        "/api/dashboard/guilds/{guild_id}/wellbeing/profiles/{subject_user_id}/tags" => put(profile_changes::write_tags), name = "wellbeing_profile_tags",
        "/api/dashboard/guilds/{guild_id}/wellbeing/profiles/{subject_user_id}/notes" => post(profile_changes::add_note), name = "wellbeing_profile_notes",
        "/api/dashboard/guilds/{guild_id}/wellbeing/profiles/{subject_user_id}/notes/{note_id}" => delete(profile_changes::remove_note), name = "wellbeing_profile_note",
        "/api/dashboard/guilds/{guild_id}/wellbeing/profiles/{subject_user_id}/notes/{note_id}/extend" => post(profile_changes::extend_note), name = "wellbeing_profile_note_extension",
        "/api/dashboard/guilds/{guild_id}/wellbeing/cases/{case_id}/reporter-reply" => post(case_follow_up::reply), name = "wellbeing_reporter_reply",
        "/api/dashboard/guilds/{guild_id}/wellbeing/cases/{case_id}/extend" => post(case_follow_up::extend), name = "wellbeing_case_extension",
        "/api/dashboard/guilds/{guild_id}/wellbeing/cases/{case_id}/plan" => post(case_tasks::apply_plan), name = "wellbeing_case_plan",
        "/api/dashboard/guilds/{guild_id}/wellbeing/cases/{case_id}/tasks" => post(case_tasks::add), name = "wellbeing_case_tasks",
        "/api/dashboard/guilds/{guild_id}/wellbeing/cases/{case_id}/tasks/{task_id}" => patch(case_tasks::change).delete(case_tasks::remove), name = "wellbeing_case_task",
        "/api/dashboard/guilds/{guild_id}/wellbeing/network/cases" => get(network_cases::read), name = "wellbeing_network_cases",
        "/api/dashboard/guilds/{guild_id}/wellbeing/network/cases/{case_id}" => get(network_cases::read_one), name = "wellbeing_network_case",
        "/api/dashboard/guilds/{guild_id}/wellbeing/network/pool" => get(network_referents::read), name = "wellbeing_network_referents",
        "/api/dashboard/guilds/{guild_id}/wellbeing/journal" => get(journal_file::read), name = "wellbeing_journal",
        "/api/dashboard/guilds/{guild_id}/wellbeing/agenda" => get(my_deadlines::read), name = "wellbeing_my_deadlines",
        "/api/dashboard/guilds/{guild_id}/wellbeing/stats" => get(figures::read), name = "wellbeing_figures",
        "/api/dashboard/guilds/{guild_id}/wellbeing/team" => get(team::read), name = "wellbeing_team",
        "/api/dashboard/guilds/{guild_id}/wellbeing/assignee-suggestion" => get(team::suggest), name = "wellbeing_assignee_suggestion",
    }
}
