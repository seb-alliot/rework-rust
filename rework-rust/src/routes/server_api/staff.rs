//! `/api/dashboard/guilds/{guild_id}/staff`, `…/leadership`, `…/evaluations`,
//! `…/api-keys` and `…/staff-server`: the staff, its poles and grades, what is
//! noted about each member, their keys and the server of the staff.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        staff::{
            activity_alerts, api_keys, blacklist, clearance_levels, clearances, evaluations,
            grade_changes, list_panels, manager_notes, member_sheet, members, organisation_chart,
            organisation_schema, poles, polls, resignations, roles as grades, separators,
            settings as staff_settings, warnings, weekly_scorecard,
        },
        staff_server,
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        // Writing a pole or a member acts on Discord roles: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/staff/roles" => get(grades::read).post(grade_changes::add), name = "staff_grades",
        "/api/dashboard/guilds/{guild_id}/staff/roles/order" => patch(grade_changes::reorder), name = "staff_grades_order",
        "/api/dashboard/guilds/{guild_id}/staff/roles/{role_id}" => patch(grade_changes::change).delete(grade_changes::remove), name = "staff_grade",
        "/api/dashboard/guilds/{guild_id}/staff/hierarchies/separators/apply" => post(separators::apply), name = "staff_separators",
        "/api/dashboard/guilds/{guild_id}/staff/hierarchies" => get(poles::read).post(forward_to_bot), name = "staff_poles",
        "/api/dashboard/guilds/{guild_id}/staff/config" => get(staff_settings::read).patch(staff_settings::change), name = "staff_settings",
        "/api/dashboard/guilds/{guild_id}/staff/clearance-levels" => get(clearance_levels::read).post(clearance_levels::add), name = "staff_clearance_levels",
        "/api/dashboard/guilds/{guild_id}/staff/clearance-levels/{level_id}" => patch(clearance_levels::change).delete(clearance_levels::remove), name = "staff_clearance_level",
        "/api/dashboard/guilds/{guild_id}/staff/{staff_user_id}/clearances" => patch(clearances::change), name = "staff_member_clearances",
        "/api/dashboard/guilds/{guild_id}/staff/list-panels" => get(list_panels::read).post(forward_to_bot), name = "staff_list_panels",
        "/api/dashboard/guilds/{guild_id}/staff/list-panels/{panel_id}" => patch(forward_to_bot).delete(list_panels::remove), name = "staff_list_panel",
        "/api/dashboard/guilds/{guild_id}/staff/org-canvas" => get(organisation_chart::read).put(organisation_chart::write), name = "staff_organisation_chart",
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
        "/api/dashboard/guilds/{guild_id}/staff-server" => get(staff_server::linked_servers::read).post(forward_to_bot), name = "staff_servers",
        "/api/dashboard/guilds/{guild_id}/staff-server/channels" => get(staff_server::channels::read), name = "staff_server_channels",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}" => patch(staff_server::links::change).delete(staff_server::links::remove), name = "staff_server_link",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}/mappings" => post(staff_server::role_mappings::add), name = "staff_server_role_mappings",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}/mappings/{mapping_id}" => delete(staff_server::role_mappings::remove), name = "staff_server_role_mapping",
    }
}
