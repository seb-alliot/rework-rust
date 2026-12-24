//! `/api/dashboard/guilds/{guild_id}/reminders`, `…/absences`, `…/tasks`,
//! `…/calls` and `…/meetings`: the planning of the staff.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        absences, planning_reminders,
        staff::{call_rights, calls, meetings, tasks},
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/reminders" => get(planning_reminders::read).post(planning_reminders::create), name = "planning_reminders",
        "/api/dashboard/guilds/{guild_id}/reminders/{reminder_id}" => delete(planning_reminders::remove), name = "planning_reminder",
        "/api/dashboard/guilds/{guild_id}/absences" => get(absences::read).post(forward_to_bot), name = "absences",
        "/api/dashboard/guilds/{guild_id}/absences/calendar-data" => get(absences::read_calendar), name = "absences_calendar",
        "/api/dashboard/guilds/{guild_id}/absences/ical-link" => get(absences::read_ical_link), name = "absences_ical_link",
        "/api/dashboard/guilds/{guild_id}/absences/ical-link/regenerate" => post(absences::renew_ical_link), name = "absences_ical_link_renewal",
        "/api/dashboard/guilds/{guild_id}/absences/config" => get(absences::read_settings).post(absences::write_settings), name = "absences_settings",
        "/api/dashboard/guilds/{guild_id}/absences/superiors" => get(absences::read_superiors), name = "absences_superiors",
        "/api/dashboard/guilds/{guild_id}/absences/planning-extras" => get(absences::read_extras), name = "absences_planning_extras",
        "/api/dashboard/guilds/{guild_id}/absences/approval" => put(absences::write_approval), name = "absences_approval",
        "/api/dashboard/guilds/{guild_id}/absences/export" => get(absences::read_export), name = "absences_export",
        // Deciding on an absence tells Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/absences/{absence_id}" => patch(forward_to_bot).delete(absences::remove), name = "absence",
        // Giving a task, planning a call or a meeting tells Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/tasks" => get(tasks::read).post(forward_to_bot), name = "staff_tasks",
        "/api/dashboard/guilds/{guild_id}/tasks/{task_id}" => patch(tasks::change).delete(tasks::remove), name = "staff_task",
        "/api/dashboard/guilds/{guild_id}/calls" => get(calls::read).post(forward_to_bot), name = "staff_calls",
        "/api/dashboard/guilds/{guild_id}/calls/config" => get(call_rights::read).post(call_rights::write), name = "staff_call_rights",
        "/api/dashboard/guilds/{guild_id}/meetings" => get(meetings::read).post(forward_to_bot), name = "staff_meetings",
    }
}
