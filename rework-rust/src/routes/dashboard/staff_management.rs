//! The poles, the grades and the members of the team:
//! `pages/dashboard/staff/staff_management/`.
use super::page;
use crate::pages::dashboard::staff::staff_management;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/staff-management" => page(staff_management::staff_management), name = "server_staff_management",
        "/dashboard/{guild_id}/staff-management/{tab}" => page(staff_management::staff_management), name = "server_staff_management_tab",
        "/dashboard/{guild_id}/staff-management/new/warning" => post(staff_management::add_warning), name = "server_staff_management_add_warning",
        "/dashboard/{guild_id}/staff-management/new/blacklisted" => post(staff_management::add_blacklisted), name = "server_staff_management_add_blacklisted",
        "/dashboard/{guild_id}/staff-management/new/poll" => post(staff_management::add_poll), name = "server_staff_management_add_poll",
        "/dashboard/{guild_id}/staff-management/new/member" => post(staff_management::add_member), name = "server_staff_management_add_member",
        "/dashboard/{guild_id}/staff-management/new/grade" => post(staff_management::add_grade), name = "server_staff_management_add_grade",
        "/dashboard/{guild_id}/staff-management/new/pole" => post(staff_management::add_pole), name = "server_staff_management_add_pole",
        "/dashboard/{guild_id}/staff-management/new/level" => post(staff_management::add_level), name = "server_staff_management_add_level",
        "/dashboard/{guild_id}/staff-management/new/panel" => post(staff_management::add_panel), name = "server_staff_management_add_panel",
        "/dashboard/{guild_id}/staff-management/warnings/{warning_id}/delete" => post(staff_management::remove_warning), name = "server_staff_management_remove_warning",
        "/dashboard/{guild_id}/staff-management/blacklist/{user_id}/lift" => post(staff_management::lift_blacklisted), name = "server_staff_management_lift_blacklisted",
        "/dashboard/{guild_id}/staff-management/polls/{poll_id}/close" => post(staff_management::close_poll), name = "server_staff_management_close_poll",
        "/dashboard/{guild_id}/staff-management/polls/{poll_id}/vote/{option_id}" => post(staff_management::vote), name = "server_staff_management_vote",
        "/dashboard/{guild_id}/staff-management/discipline" => post(staff_management::change_discipline), name = "server_staff_management_change_discipline",
        "/dashboard/{guild_id}/staff-management/places" => post(staff_management::change_places), name = "server_staff_management_change_places",
        "/dashboard/{guild_id}/staff-management/separators" => post(staff_management::apply_separators), name = "server_staff_management_apply_separators",
        "/dashboard/{guild_id}/staff-management/members/{user_id}/grade/{way}" => post(staff_management::shift_grade), name = "server_staff_management_shift_grade",
        "/dashboard/{guild_id}/staff-management/members/{user_id}/tutor" => post(staff_management::switch_tutor), name = "server_staff_management_switch_tutor",
        "/dashboard/{guild_id}/staff-management/members/{user_id}/status/{status}" => post(staff_management::change_status), name = "server_staff_management_change_status",
        "/dashboard/{guild_id}/staff-management/members/{user_id}/poles" => post(staff_management::add_member_pole), name = "server_staff_management_add_member_pole",
        "/dashboard/{guild_id}/staff-management/members/{user_id}/poles/{pole_id}/delete" => post(staff_management::remove_member_pole), name = "server_staff_management_remove_member_pole",
        "/dashboard/{guild_id}/staff-management/members/{user_id}/levels" => post(staff_management::change_member_levels), name = "server_staff_management_change_member_levels",
        "/dashboard/{guild_id}/staff-management/members/{user_id}/move" => post(staff_management::move_member), name = "server_staff_management_move_member",
        "/dashboard/{guild_id}/staff-management/grades/{role_id}" => post(staff_management::change_grade), name = "server_staff_management_change_grade",
        "/dashboard/{guild_id}/staff-management/grades/{role_id}/delete" => post(staff_management::remove_grade), name = "server_staff_management_remove_grade",
        "/dashboard/{guild_id}/staff-management/grades/{role_id}/move" => post(staff_management::move_grade), name = "server_staff_management_move_grade",
        "/dashboard/{guild_id}/staff-management/poles/{pole_id}" => post(staff_management::change_pole), name = "server_staff_management_change_pole",
        "/dashboard/{guild_id}/staff-management/poles/{pole_id}/delete" => post(staff_management::remove_pole), name = "server_staff_management_remove_pole",
        "/dashboard/{guild_id}/staff-management/poles/{pole_id}/import" => post(staff_management::import_grade), name = "server_staff_management_import_grade",
        "/dashboard/{guild_id}/staff-management/poles/{pole_id}/move" => post(staff_management::move_pole), name = "server_staff_management_move_pole",
        "/dashboard/{guild_id}/staff-management/levels/{level_id}" => post(staff_management::change_level), name = "server_staff_management_change_level",
        "/dashboard/{guild_id}/staff-management/levels/{level_id}/delete" => post(staff_management::remove_level), name = "server_staff_management_remove_level",
        "/dashboard/{guild_id}/staff-management/panels/{panel_id}" => post(staff_management::change_panel), name = "server_staff_management_change_panel",
        "/dashboard/{guild_id}/staff-management/panels/{panel_id}/delete" => post(staff_management::remove_panel), name = "server_staff_management_remove_panel",
        "/dashboard/{guild_id}/staff-management/canvas" => post(staff_management::write_canvas), name = "server_staff_management_write_canvas",
        "/dashboard/{guild_id}/staff-management/canvas/frames" => post(staff_management::add_frame), name = "server_staff_management_add_frame",
        "/dashboard/{guild_id}/staff-management/canvas/poles" => post(staff_management::add_drawn_pole), name = "server_staff_management_add_drawn_pole",
    }
}
