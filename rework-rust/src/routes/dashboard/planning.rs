//! The planning of the team: `pages/dashboard/staff/planning/`.
use super::page;
use crate::pages::dashboard::staff::planning;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/planning" => page(planning::planning), name = "server_planning",
        "/dashboard/{guild_id}/planning/{tab}" => page(planning::planning), name = "server_planning_tab",
        "/dashboard/{guild_id}/planning/new/meeting" => post(planning::add_meeting), name = "server_planning_add_meeting",
        "/dashboard/{guild_id}/planning/new/call" => post(planning::add_call), name = "server_planning_add_call",
        "/dashboard/{guild_id}/planning/new/absence" => post(planning::add_absence), name = "server_planning_add_absence",
        "/dashboard/{guild_id}/planning/new/task" => post(planning::add_task), name = "server_planning_new_task",
        "/dashboard/{guild_id}/planning/new/server_event" => post(planning::add_server_event), name = "server_planning_add_server_event",
        "/dashboard/{guild_id}/planning/new/reminder" => post(planning::add_reminder), name = "server_planning_add_reminder",
        "/dashboard/{guild_id}/planning/reminders" => post(planning::add_reminder_about), name = "server_planning_reminders",
        "/dashboard/{guild_id}/planning/reminders/{item_id}/delete" => post(planning::remove_reminder), name = "server_planning_remove_reminder",
        "/dashboard/{guild_id}/planning/meetings/{item_id}" => post(planning::change_meeting), name = "server_planning_meeting",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/status/{status}" => post(planning::set_meeting_status), name = "server_planning_set_meeting_status",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/answer" => post(planning::excuse_from_meeting), name = "server_planning_excuse_from_meeting",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/answer/{status}" => post(planning::answer_meeting), name = "server_planning_answer_meeting",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/move" => post(planning::move_meeting), name = "server_planning_move_meeting",
        "/dashboard/{guild_id}/planning/meetings/{item_id}/delete" => post(planning::remove_meeting), name = "server_planning_remove_meeting",
        "/dashboard/{guild_id}/planning/calls/rights" => post(planning::change_call_rights), name = "server_planning_change_call_rights",
        "/dashboard/{guild_id}/planning/calls/{item_id}/move" => post(planning::move_call), name = "server_planning_move_call",
        "/dashboard/{guild_id}/planning/calls/{item_id}/delete" => post(planning::remove_call), name = "server_planning_remove_call",
        "/dashboard/{guild_id}/planning/absences/approval/{is_on}" => post(planning::change_approval), name = "server_planning_change_approval",
        "/dashboard/{guild_id}/planning/absences/{item_id}/status/{status}" => post(planning::set_absence_status), name = "server_planning_set_absence_status",
        "/dashboard/{guild_id}/planning/absences/{item_id}/delete" => post(planning::remove_absence), name = "server_planning_remove_absence",
        "/dashboard/{guild_id}/planning/tasks" => post(planning::add_task), name = "server_planning_tasks",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/status/{status}" => post(planning::set_task_status), name = "server_planning_set_task_status",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/move" => post(planning::move_task), name = "server_planning_move_task",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/undated" => post(planning::undate_task), name = "server_planning_undate_task",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/delete" => post(planning::remove_task), name = "server_planning_remove_task",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/pins/{list_id}" => post(planning::add_pin), name = "server_planning_add_pin",
        "/dashboard/{guild_id}/planning/tasks/{item_id}/pins/{list_id}/{pin_id}/remove" => post(planning::remove_pin), name = "server_planning_remove_pin",
    }
}
