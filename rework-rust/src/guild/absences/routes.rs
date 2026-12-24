//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/absences`.
use runique::prelude::*;

use super::{
    read, read_calendar, read_export, read_extras, read_ical_link, read_settings, read_superiors,
    remove, renew_ical_link, write_approval, write_settings,
};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/absences" => get(read).post(forward_to_bot), name = "absences",
        "/api/dashboard/guilds/{guild_id}/absences/calendar-data" => get(read_calendar), name = "absences_calendar",
        "/api/dashboard/guilds/{guild_id}/absences/ical-link" => get(read_ical_link), name = "absences_ical_link",
        "/api/dashboard/guilds/{guild_id}/absences/ical-link/regenerate" => post(renew_ical_link), name = "absences_ical_link_renewal",
        "/api/dashboard/guilds/{guild_id}/absences/config" => get(read_settings).post(write_settings), name = "absences_settings",
        "/api/dashboard/guilds/{guild_id}/absences/superiors" => get(read_superiors), name = "absences_superiors",
        "/api/dashboard/guilds/{guild_id}/absences/planning-extras" => get(read_extras), name = "absences_planning_extras",
        "/api/dashboard/guilds/{guild_id}/absences/approval" => put(write_approval), name = "absences_approval",
        "/api/dashboard/guilds/{guild_id}/absences/export" => get(read_export), name = "absences_export",
        // Deciding on an absence tells Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/absences/{absence_id}" => patch(forward_to_bot).delete(remove), name = "absence",
    }
}
