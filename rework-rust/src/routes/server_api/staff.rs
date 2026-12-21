//! `/api/dashboard/guilds/{guild_id}/doing-lists`, `…/recruitment/forms`,
//! `…/simulation` and `…/reminders`: the staff's boards, the forms its
//! candidates answer, the exercises its moderators train on and the reminders
//! of its planning.
use crate::{
    bot::relay::forward_to_bot,
    guild::{absences, doing_lists, planning_reminders, recruitment_forms, simulation},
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
    }
}
