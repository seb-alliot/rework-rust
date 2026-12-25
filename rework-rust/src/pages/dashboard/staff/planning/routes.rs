//! The addresses this crate answers, under `/dashboard/{guild_id}/planning`.
use runique::prelude::*;

use super::{
    add_absence, add_call, add_meeting, add_pin, add_reminder, add_reminder_about,
    add_server_event, add_task, answer_meeting, change_approval, change_call_rights,
    change_meeting, excuse_from_meeting, move_call, move_meeting, move_task, planning,
    remove_absence, remove_call, remove_meeting, remove_pin, remove_reminder, remove_task,
    set_absence_status, set_meeting_status, set_task_status, undate_task,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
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
        "/dashboard/{guild_id}/planning/tasks/{item_id}/undated" => post(undate_task), name = "server_planning_remove_task_date",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/delete" => post(remove_task), name = "server_planning_remove_task",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/pins/{list_id}" => post(add_pin), name = "server_planning_add_pin",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/pins/{list_id}/{pin_id}/remove" => post(remove_pin), name = "server_planning_remove_pin",
    }
}
