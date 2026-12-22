//! `/api/dashboard/guilds/{guild_id}/staff`, `…/tutoring`, `…/doing-lists`,
//! `…/recruitment/forms`, `…/simulation` and `…/reminders`: the staff and its
//! poles, its boards, the forms its candidates answer, the exercises its
//! moderators train on and the reminders of its planning.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        absences, doing_lists, planning_reminders, recruitment, recruitment_forms, simulation,
        staff::{
            activity_alerts, api_keys, calls, clearance_levels, list_panels, manager_notes,
            meetings, member_sheet, organisation_chart, poles, polls, resignations,
            roles as grades, settings as staff_settings, tasks, weekly_scorecard,
        },
        staff_server, tutoring,
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/doing-lists" => get(doing_lists::read).post(doing_lists::create), name = "doing_lists",
        "/api/dashboard/guilds/{guild_id}/doing-lists/assignees" => get(doing_lists::read_assignees), name = "doing_list_assignees",
        "/api/dashboard/guilds/{guild_id}/doing-lists/search" => get(doing_lists::search), name = "doing_list_search",
        "/api/dashboard/guilds/{guild_id}/doing-lists/for/{source}" => get(doing_lists::read_for_source), name = "doing_lists_for_source",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}" => get(doing_lists::read_one).patch(doing_lists::change).delete(doing_lists::remove), name = "doing_list",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns/order" => put(doing_lists::steps::reorder), name = "doing_list_steps_order",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns" => post(doing_lists::steps::add), name = "doing_list_steps",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns/{column_id}" => patch(doing_lists::steps::change).delete(doing_lists::steps::remove), name = "doing_list_step",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items" => post(doing_lists::cards::add), name = "doing_list_cards",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}" => patch(doing_lists::cards::change).delete(doing_lists::cards::remove), name = "doing_list_card",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/events" => get(doing_lists::card_thread::read_thread), name = "doing_list_card_thread",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/comments" => post(doing_lists::card_thread::add_comment), name = "doing_list_card_comments",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/comments/{event_id}" => patch(doing_lists::card_thread::change_comment).delete(doing_lists::card_thread::remove_comment), name = "doing_list_card_comment",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/links" => post(doing_lists::card_thread::add_link), name = "doing_list_card_links",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/links/{link_id}" => delete(doing_lists::card_thread::remove_link), name = "doing_list_card_link",

        "/api/dashboard/guilds/{guild_id}/recruitment/forms" => get(recruitment_forms::read).post(recruitment_forms::create), name = "recruitment_forms",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/templates" => get(recruitment_forms::read_templates), name = "recruitment_form_templates",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}" => get(recruitment_forms::read_one).patch(recruitment_forms::change).delete(recruitment_forms::remove), name = "recruitment_form",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/regenerate-key" => post(recruitment_forms::api_keys::regenerate), name = "recruitment_form_new_key",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/script" => get(recruitment_forms::google_script::read), name = "recruitment_form_script",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/responses" => get(recruitment_forms::read_answers), name = "recruitment_form_answers",

        "/api/dashboard/guilds/{guild_id}/simulation" => get(simulation::read), name = "simulation",
        "/api/dashboard/guilds/{guild_id}/simulation/config" => patch(simulation::configure), name = "simulation_config",
        "/api/dashboard/guilds/{guild_id}/simulation/sessions" => get(simulation::sessions::read), name = "simulation_sessions",
        "/api/dashboard/guilds/{guild_id}/simulation/sessions/{session_id}" => get(simulation::sessions::read_one), name = "simulation_session",
        "/api/dashboard/guilds/{guild_id}/simulation/scenarios" => post(simulation::scenarios::create).patch(simulation::scenarios::validate), name = "simulation_scenarios",
        "/api/dashboard/guilds/{guild_id}/simulation/scenarios/{scenario_id}" => put(simulation::scenarios::change).delete(simulation::scenarios::remove), name = "simulation_scenario",

        "/api/dashboard/guilds/{guild_id}/reminders" => get(planning_reminders::read).post(planning_reminders::create), name = "planning_reminders",
        "/api/dashboard/guilds/{guild_id}/reminders/{reminder_id}" => delete(planning_reminders::remove), name = "planning_reminder",
        "/api/dashboard/guilds/{guild_id}/absences" => get(absences::read).post(forward_to_bot), name = "absences",
        "/api/dashboard/guilds/{guild_id}/absences/calendar-data" => get(absences::read_calendar), name = "absences_calendar",
        "/api/dashboard/guilds/{guild_id}/absences/ical-link" => get(absences::read_ical_link), name = "absences_ical_link",
        "/api/dashboard/guilds/{guild_id}/absences/ical-link/regenerate" => post(absences::renew_ical_link), name = "absences_ical_link_renewal",
        "/api/dashboard/guilds/{guild_id}/absences/config" => get(absences::read_settings).post(absences::write_settings), name = "absences_settings",

        // Writing the staff acts on Discord roles: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/staff/roles" => get(grades::read).post(forward_to_bot), name = "staff_grades",
        "/api/dashboard/guilds/{guild_id}/staff/hierarchies" => get(poles::read).post(forward_to_bot), name = "staff_poles",
        "/api/dashboard/guilds/{guild_id}/staff/config" => get(staff_settings::read).patch(forward_to_bot), name = "staff_settings",
        "/api/dashboard/guilds/{guild_id}/staff/clearance-levels" => get(clearance_levels::read).post(forward_to_bot), name = "staff_clearance_levels",
        "/api/dashboard/guilds/{guild_id}/staff/list-panels" => get(list_panels::read).post(forward_to_bot), name = "staff_list_panels",
        "/api/dashboard/guilds/{guild_id}/staff/org-canvas" => get(organisation_chart::read).put(organisation_chart::write), name = "staff_organisation_chart",
        "/api/dashboard/guilds/{guild_id}/staff/polls" => get(polls::read).post(forward_to_bot), name = "staff_polls",
        "/api/dashboard/guilds/{guild_id}/staff/polls/vote" => post(polls::cast_vote), name = "staff_poll_vote",
        "/api/dashboard/guilds/{guild_id}/staff/polls/{poll_id}/close" => patch(polls::close), name = "staff_poll_close",
        // Changing a member, and writing a note about one, tell Discord: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/staff/alerts" => get(activity_alerts::read), name = "staff_activity_alerts",
        "/api/dashboard/guilds/{guild_id}/staff/members/{user_id}" => get(member_sheet::read).patch(forward_to_bot), name = "staff_member_sheet",
        "/api/dashboard/guilds/{guild_id}/staff/members/{user_id}/scorecard" => get(weekly_scorecard::read), name = "staff_weekly_scorecard",
        "/api/dashboard/guilds/{guild_id}/staff/{staff_user_id}/notes" => get(manager_notes::read).post(forward_to_bot), name = "staff_manager_notes",
        "/api/dashboard/guilds/{guild_id}/staff/resignations" => get(resignations::read).post(forward_to_bot), name = "staff_resignations",

        // The tutorings themselves grant roles and write to boards: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/tutoring/config" => get(tutoring::settings::read).patch(tutoring::settings::configure), name = "tutoring_settings",
        "/api/dashboard/guilds/{guild_id}/tutoring/items" => get(tutoring::objectives::read).post(forward_to_bot), name = "tutoring_objectives",
        "/api/dashboard/guilds/{guild_id}/tutoring/items/{item_id}" => delete(tutoring::objectives::remove), name = "tutoring_objective",
        "/api/dashboard/guilds/{guild_id}/tutoring/overview" => get(tutoring::overview::read), name = "tutoring_overview",
        "/api/dashboard/guilds/{guild_id}/tutoring/candidates" => get(tutoring::candidates::read), name = "tutoring_candidates",
        "/api/dashboard/guilds/{guild_id}/tutoring/apprentice-progress" => get(tutoring::ongoing_in_full::read_own), name = "tutoring_own_progress",
        "/api/dashboard/guilds/{guild_id}/tutoring/tutor-dashboard" => get(tutoring::ongoing_in_full::read_tutored), name = "tutoring_tutored",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}" => get(tutoring::tutoring_sheet::read).patch(tutoring::tutoring_changes::change).delete(tutoring::tutoring_changes::remove), name = "tutoring_sheet",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/missions-board" => post(tutoring::tutoring_changes::open_missions), name = "tutoring_missions_board",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/logs" => post(tutoring::tutoring_changes::add_log), name = "tutoring_logbook",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/grants" => delete(tutoring::tutoring_changes::take_back_modules), name = "tutoring_unlocked_modules",
        // Planning a task, a call, a meeting or a trial period tells Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/tasks" => get(tasks::read).post(forward_to_bot), name = "staff_tasks",
        "/api/dashboard/guilds/{guild_id}/calls" => get(calls::read).post(forward_to_bot), name = "staff_calls",
        "/api/dashboard/guilds/{guild_id}/meetings" => get(meetings::read).post(forward_to_bot), name = "staff_meetings",
        "/api/dashboard/guilds/{guild_id}/testing-periods" => get(tutoring::trial_periods::read).post(forward_to_bot), name = "trial_periods",
        "/api/dashboard/guilds/{guild_id}/api-keys" => get(api_keys::read).post(forward_to_bot), name = "staff_api_keys",
        // Deciding on a candidature and writing a panel post on Discord: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/recruitment/candidatures" => get(recruitment::candidatures::read).post(forward_to_bot), name = "recruitment_candidatures",
        "/api/dashboard/guilds/{guild_id}/recruitment/panels" => get(recruitment::status_panels::read).post(forward_to_bot), name = "recruitment_panels",
        "/api/dashboard/guilds/{guild_id}/recruitment/tutors" => get(recruitment::eligible_tutors::read), name = "recruitment_tutors",
        "/api/dashboard/guilds/{guild_id}/staff-server/{link_id}/mappings/{mapping_id}" => delete(staff_server::role_mappings::remove), name = "staff_server_role_mapping",
    }
}
