//! The addresses this crate answers, under `/dashboard/{guild_id}/planning`.
use runique::prelude::*;

use super::{
    add_absence, add_call, add_date_poll, add_meeting, add_pin, add_reminder, add_reminder_about,
    add_server_event, add_task, answer_meeting, change_approval, change_call_rights,
    change_meeting, change_task_field, close_date_poll, excuse_from_meeting, move_call,
    move_meeting, move_task, planning, remove_absence, remove_call, remove_date_poll,
    remove_meeting, remove_pin, remove_reminder, remove_task, rename_call, rename_meeting,
    save_availability, set_absence_status, set_meeting_status, set_task_length, set_task_status,
    team_availability, undate_task, vote_on_date,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    planned().merge(team_times())
}

/// The page, and what is on the planning.
fn planned() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/planning" => page(planning), name = "server_planning",
        "/dashboard/{guild_id}/planning/{tab}" => page(planning), name = "server_planning_tab",
        "/dashboard/{guild_id}/planning/new/meeting" => post(add_meeting), name = "server_planning_add_meeting",
        "/dashboard/{guild_id}/planning/new/call" => post(add_call), name = "server_planning_add_call",
        "/dashboard/{guild_id}/planning/new/absence" => post(add_absence), name = "server_planning_add_absence",
        "/dashboard/{guild_id}/planning/new/task" => post(add_task), name = "server_planning_new_task",
        "/dashboard/{guild_id}/planning/new/server_event" => post(add_server_event), name = "server_planning_add_server_event",
        "/dashboard/{guild_id}/planning/new/reminder" => post(add_reminder), name = "server_planning_add_reminder",
        "/dashboard/{guild_id}/planning/reminders" => post(add_reminder_about), name = "server_planning_reminders",
        "/dashboard/{guild_id}/planning/reminders/{item_id}/delete" => post(remove_reminder), name = "server_planning_remove_reminder",
        "/dashboard/{guild_id}/planning/meetings/{item_id}" => post(change_meeting), name = "server_planning_meeting",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/status/{status}" => post(set_meeting_status), name = "server_planning_set_meeting_status",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/answer" => post(excuse_from_meeting), name = "server_planning_excuse_from_meeting",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/answer/{status}" => post(answer_meeting), name = "server_planning_answer_meeting",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/move" => post(move_meeting), name = "server_planning_move_meeting",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/delete" => post(remove_meeting), name = "server_planning_remove_meeting",
        "/dashboard/{guild_id}/planning/calls/rights" => post(change_call_rights), name = "server_planning_change_call_rights",
        "/dashboard/{guild_id}/planning/calls/{item_id}/move" => post(move_call), name = "server_planning_move_call",
        "/dashboard/{guild_id}/planning/calls/{item_id}/delete" => post(remove_call), name = "server_planning_remove_call",
        "/dashboard/{guild_id}/planning/absences/approval/{is_on}" => post(change_approval), name = "server_planning_change_approval",
        "/dashboard/{guild_id}/planning/absences/{item_id}/status/{status}" => post(set_absence_status), name = "server_planning_set_absence_status",
        "/dashboard/{guild_id}/planning/absences/{item_id}/delete" => post(remove_absence), name = "server_planning_remove_absence",
        "/dashboard/{guild_id}/planning/tasks" => post(add_task), name = "server_planning_tasks",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/status/{status}" => post(set_task_status), name = "server_planning_set_task_status",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/move" => post(move_task), name = "server_planning_move_task",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/fields" => post(change_task_field), name = "server_planning_change_task_field",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/length/{minutes}" => post(set_task_length), name = "server_planning_set_task_length",
        "/dashboard/{guild_id}/planning/calls/{item_id}/title" => post(rename_call), name = "server_planning_rename_call",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/title" => post(rename_meeting), name = "server_planning_rename_meeting",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/undated" => post(undate_task), name = "server_planning_remove_task_date",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/delete" => post(remove_task), name = "server_planning_remove_task",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/pins/{list_id}" => post(add_pin), name = "server_planning_add_pin",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/pins/{list_id}/{pin_id}/remove" => post(remove_pin), name = "server_planning_remove_pin",
    }
}

/// What helps to find a time.
fn team_times() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/planning/date-polls" => post(add_date_poll), name = "server_planning_add_date_poll",
        "/dashboard/{guild_id}/planning/date-polls/{poll_id}/votes" => post(vote_on_date), name = "server_planning_vote_on_date",
        "/dashboard/{guild_id}/planning/date-polls/{poll_id}/close" => post(close_date_poll), name = "server_planning_close_date_poll",
        "/dashboard/{guild_id}/planning/date-polls/{poll_id}/delete" => post(remove_date_poll), name = "server_planning_remove_date_poll",
        "/dashboard/{guild_id}/planning/availability" => post(save_availability), name = "server_planning_save_availability",
        "/dashboard/{guild_id}/planning/availability/team" => get(team_availability), name = "server_planning_team_availability",
    }
}
