//! The wellbeing of the members: `pages/dashboard/staff/wellbeing/`.
use super::page;
use crate::pages::dashboard::staff::wellbeing;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/wellbeing" => page(wellbeing::wellbeing), name = "server_wellbeing",
        "/dashboard/{guild_id}/wellbeing/cases/new" => post(wellbeing::open_new_case), name = "server_wellbeing_case_new",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/change" => post(wellbeing::change_case), name = "server_wellbeing_case_change",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/referent" => post(wellbeing::give_to_network), name = "server_wellbeing_case_referent",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/notes" => post(wellbeing::add_case_note), name = "server_wellbeing_case_notes",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/notes/{note_id}" => post(wellbeing::correct_case_note), name = "server_wellbeing_case_note",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/reply" => post(wellbeing::answer_reporter), name = "server_wellbeing_case_reply",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/tasks" => post(wellbeing::add_case_task), name = "server_wellbeing_case_tasks",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/tasks/{task_id}" => post(wellbeing::tick_case_task), name = "server_wellbeing_case_task",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/tasks/{task_id}/remove" => post(wellbeing::remove_case_task), name = "server_wellbeing_case_task_remove",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/plan" => post(wellbeing::apply_case_plan), name = "server_wellbeing_case_plan",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/documents" => post(wellbeing::add_case_document), name = "server_wellbeing_case_documents",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/documents/{document_id}/remove" => post(wellbeing::remove_case_document), name = "server_wellbeing_case_document_remove",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/{deed}" => post(wellbeing::act_on_case), name = "server_wellbeing_case_deed",
        "/dashboard/{guild_id}/wellbeing/network/{case_id}" => page(wellbeing::entrusted_case), name = "server_wellbeing_network_case",
        "/dashboard/{guild_id}/wellbeing/network/{case_id}/notes" => post(wellbeing::add_network_note), name = "server_wellbeing_network_notes",
        "/dashboard/{guild_id}/wellbeing/signals/{signal_id}/dismiss" => post(wellbeing::dismiss_signal), name = "server_wellbeing_signal_dismiss",
        "/dashboard/{guild_id}/wellbeing/profiles/{user_id}/tags" => post(wellbeing::tag_person), name = "server_wellbeing_person_tags",
        "/dashboard/{guild_id}/wellbeing/profiles/{user_id}/notes" => post(wellbeing::add_person_note), name = "server_wellbeing_person_notes",
        "/dashboard/{guild_id}/wellbeing/profiles/{user_id}/notes/{note_id}/extend" => post(wellbeing::extend_person_note), name = "server_wellbeing_person_note_extend",
        "/dashboard/{guild_id}/wellbeing/profiles/{user_id}/notes/{note_id}/delete" => post(wellbeing::delete_person_note), name = "server_wellbeing_person_note_delete",
        "/dashboard/{guild_id}/wellbeing/columns/new" => post(wellbeing::add_step), name = "server_wellbeing_step_new",
        "/dashboard/{guild_id}/wellbeing/columns/{column_id}" => post(wellbeing::rename_step), name = "server_wellbeing_step_rename",
        "/dashboard/{guild_id}/wellbeing/columns/{column_id}/remove" => post(wellbeing::remove_step), name = "server_wellbeing_step_remove",
        "/dashboard/{guild_id}/wellbeing/resources/line" => page(wellbeing::new_resource), name = "server_wellbeing_resource_line",
        "/dashboard/{guild_id}/wellbeing/resources/save" => post(wellbeing::save_resources), name = "server_wellbeing_resources_save",
        "/dashboard/{guild_id}/wellbeing/panel" => post(wellbeing::post_panel), name = "server_wellbeing_panel_post",
        "/dashboard/{guild_id}/wellbeing/custom/import" => post(wellbeing::import_words), name = "server_wellbeing_words_import",
        "/dashboard/{guild_id}/wellbeing/custom/crisisTasks/usual" => post(wellbeing::use_usual_steps), name = "server_wellbeing_words_usual_steps",
        "/dashboard/{guild_id}/wellbeing/custom/plans/{at}/line" => page(wellbeing::new_plan_task), name = "server_wellbeing_words_plan_task_line",
        "/dashboard/{guild_id}/wellbeing/custom/{block}" => post(wellbeing::save_words), name = "server_wellbeing_words_save",
        "/dashboard/{guild_id}/wellbeing/custom/{block}/line" => page(wellbeing::new_word), name = "server_wellbeing_words_line",
        "/dashboard/{guild_id}/wellbeing/access/ask" => post(wellbeing::ask_access), name = "server_wellbeing_access_ask",
        "/dashboard/{guild_id}/wellbeing/access/{access_id}/end" => post(wellbeing::end_access), name = "server_wellbeing_access_end",
        "/dashboard/{guild_id}/wellbeing/access/{access_id}/decide/{answer}" => post(wellbeing::decide_access), name = "server_wellbeing_access_decide",
        "/dashboard/{guild_id}/wellbeing/access-review" => post(wellbeing::confirm_accesses), name = "server_wellbeing_access_review_confirm",
        "/dashboard/{guild_id}/wellbeing/dissolution/cancel" => post(wellbeing::cancel_dissolution), name = "server_wellbeing_dissolution_cancel",
        "/dashboard/{guild_id}/wellbeing/config" => post(wellbeing::save_settings), name = "server_wellbeing_settings_save",
    }
}
