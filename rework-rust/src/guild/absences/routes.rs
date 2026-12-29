//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/absences`,
//! and the calendar of a member of the staff.
use runique::prelude::*;

use super::{
    add, decide, read, read_calendar, read_export, read_extras, read_ical_feed, read_ical_link,
    read_settings, read_superiors, remove, renew_ical_link, write_approval, write_settings,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/absences" => get(read).post(add), name = "absences",
        "/api/dashboard/guilds/{guild_id}/absences/calendar-data" => get(read_calendar), name = "absences_calendar",
        "/api/dashboard/guilds/{guild_id}/absences/ical-link" => get(read_ical_link), name = "absences_ical_link",
        "/api/dashboard/guilds/{guild_id}/absences/ical-link/regenerate" => post(renew_ical_link), name = "absences_ical_link_renewal",
        "/api/dashboard/guilds/{guild_id}/absences/config" => get(read_settings).post(write_settings), name = "absences_settings",
        "/api/dashboard/guilds/{guild_id}/absences/superiors" => get(read_superiors), name = "absences_superiors",
        "/api/dashboard/guilds/{guild_id}/absences/planning-extras" => get(read_extras), name = "absences_planning_extras",
        "/api/dashboard/guilds/{guild_id}/absences/approval" => put(write_approval), name = "absences_approval",
        "/api/dashboard/guilds/{guild_id}/absences/export" => get(read_export), name = "absences_export",
        "/api/public/planning/{file}" => get(read_ical_feed), name = "staff_planning_calendar",
        "/api/dashboard/guilds/{guild_id}/absences/{absence_id}" => patch(decide).delete(remove), name = "absence",
    }
}
