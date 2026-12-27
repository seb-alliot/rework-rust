//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::settings;
use crate::{
    agenda::{availability, call_rights, calls, date_polls, meetings, polls, tasks},
    discipline::{blacklist, warnings},
    evaluation::{activity_alerts, evaluations, weekly_scorecard},
    organisation::{
        grade_changes, list_panels, organisation_chart, organisation_schema, poles, roles,
        separators,
    },
    team::{
        api_keys, clearance_levels, clearances, manager_notes, member_sheet, members, resignations,
    },
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // Giving a task, planning a call or a meeting tells Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/tasks" => get(tasks::read).post(forward_to_bot), name = "staff_tasks",
        "/api/dashboard/guilds/{guild_id}/tasks/{task_id}" => patch(tasks::change).delete(tasks::remove), name = "staff_task",
        "/api/dashboard/guilds/{guild_id}/calls" => get(calls::read).post(forward_to_bot), name = "staff_calls",
        "/api/dashboard/guilds/{guild_id}/calls/config" => get(call_rights::read).post(call_rights::save_call_rights), name = "staff_call_rights",
        "/api/dashboard/guilds/{guild_id}/meetings" => get(meetings::read).post(forward_to_bot), name = "staff_meetings",
        // Writing a pole or a member acts on Discord roles: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/staff/roles" => get(roles::read).post(grade_changes::add), name = "staff_grades",
        "/api/dashboard/guilds/{guild_id}/staff/roles/order" => patch(grade_changes::reorder), name = "staff_grades_order",
        "/api/dashboard/guilds/{guild_id}/staff/roles/{role_id}" => patch(grade_changes::change).delete(grade_changes::remove), name = "staff_grade",
        "/api/dashboard/guilds/{guild_id}/staff/hierarchies/separators/apply" => post(separators::apply), name = "staff_separators",
        "/api/dashboard/guilds/{guild_id}/staff/hierarchies" => get(poles::read).post(forward_to_bot), name = "staff_poles",
        "/api/dashboard/guilds/{guild_id}/staff/config" => get(settings::read).patch(settings::change), name = "staff_settings",
        "/api/dashboard/guilds/{guild_id}/staff/clearance-levels" => get(clearance_levels::read).post(clearance_levels::add), name = "staff_clearance_levels",
        "/api/dashboard/guilds/{guild_id}/staff/clearance-levels/{level_id}" => patch(clearance_levels::change).delete(clearance_levels::remove), name = "staff_clearance_level",
        "/api/dashboard/guilds/{guild_id}/staff/{staff_user_id}/clearances" => patch(clearances::change), name = "staff_member_clearances",
        "/api/dashboard/guilds/{guild_id}/staff/list-panels" => get(list_panels::read).post(forward_to_bot), name = "staff_list_panels",
        "/api/dashboard/guilds/{guild_id}/staff/list-panels/{panel_id}" => patch(forward_to_bot).delete(list_panels::remove), name = "staff_list_panel",
        "/api/dashboard/guilds/{guild_id}/staff/org-canvas" => get(organisation_chart::read).put(organisation_chart::save_chart), name = "staff_organisation_chart",
        // The bot tells who is invited, and makes the meeting or the call.
        "/api/dashboard/guilds/{guild_id}/date-polls" => get(date_polls::read).post(forward_to_bot), name = "staff_date_polls",
        "/api/dashboard/guilds/{guild_id}/date-polls/{poll_id}" => delete(date_polls::remove), name = "staff_date_poll",
        "/api/dashboard/guilds/{guild_id}/date-polls/{poll_id}/vote" => post(date_polls::vote), name = "staff_date_poll_vote",
        "/api/dashboard/guilds/{guild_id}/date-polls/{poll_id}/close" => post(forward_to_bot), name = "staff_date_poll_close",
        "/api/dashboard/guilds/{guild_id}/staff-availability" => get(availability::read).put(availability::save), name = "staff_availability",
        "/api/dashboard/guilds/{guild_id}/staff/polls" => get(polls::read).post(forward_to_bot), name = "staff_polls",
        "/api/dashboard/guilds/{guild_id}/staff/polls/vote" => post(polls::cast_vote), name = "staff_poll_vote",
        "/api/dashboard/guilds/{guild_id}/staff/polls/{poll_id}/close" => patch(polls::close), name = "staff_poll_close",
        // Changing a member, and writing a note about one, tell Discord: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/staff/alerts" => get(activity_alerts::read), name = "staff_activity_alerts",
        "/api/dashboard/guilds/{guild_id}/leadership" => get(activity_alerts::read_for_leadership), name = "staff_leadership",
        "/api/dashboard/guilds/{guild_id}/staff/members" => get(members::read).post(forward_to_bot), name = "staff_members",
        "/api/dashboard/guilds/{guild_id}/staff/warnings" => get(warnings::read).post(forward_to_bot), name = "staff_warnings",
        "/api/dashboard/guilds/{guild_id}/staff/warnings/{warning_id}" => delete(warnings::remove), name = "staff_warning",
        "/api/dashboard/guilds/{guild_id}/staff/blacklist/{user_id}" => delete(blacklist::remove), name = "staff_blacklisted",
        "/api/dashboard/guilds/{guild_id}/staff/hierarchies/schema" => get(organisation_schema::read), name = "staff_organisation_schema",
        "/api/dashboard/guilds/{guild_id}/evaluations" => get(evaluations::read), name = "staff_evaluations",
        "/api/dashboard/guilds/{guild_id}/staff/members/{user_id}" => get(member_sheet::read).patch(forward_to_bot), name = "staff_member_sheet",
        "/api/dashboard/guilds/{guild_id}/staff/members/{user_id}/tutor" => post(members::switch_tutor), name = "staff_tutor",
        "/api/dashboard/guilds/{guild_id}/staff/members/{user_id}/scorecard" => get(weekly_scorecard::read), name = "staff_weekly_scorecard",
        "/api/dashboard/guilds/{guild_id}/staff/{staff_user_id}/notes" => get(manager_notes::read).post(forward_to_bot), name = "staff_manager_notes",
        "/api/dashboard/guilds/{guild_id}/staff/{staff_user_id}/notes/{note_id}" => delete(manager_notes::remove), name = "staff_manager_note",
        "/api/dashboard/guilds/{guild_id}/staff/resignations" => get(resignations::read).post(forward_to_bot), name = "staff_resignations",
        "/api/dashboard/guilds/{guild_id}/api-keys" => get(api_keys::read).post(api_keys::add), name = "staff_api_keys",
        "/api/dashboard/guilds/{guild_id}/api-keys/{key_id}" => delete(api_keys::revoke), name = "staff_api_key",
    }
}
