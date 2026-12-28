//! The addresses this crate answers, under `/dashboard/{guild_id}/wellbeing`.
use runique::prelude::*;

use super::{
    act_on_case, add_case_document, add_case_note, add_case_task, add_network_note,
    add_person_note, add_step, answer_reporter, apply_case_plan, ask_access, cancel_dissolution,
    change_case, confirm_accesses, correct_case_note, decide_access, delete_person_note,
    dismiss_signal, end_access, entrusted_case, extend_person_note, give_to_network, import_words,
    new_plan_task, new_resource, new_word, open_new_case, post_panel, print_case,
    remove_case_document, remove_case_task, remove_step, rename_step, save_resources,
    save_settings, save_words, tag_person, tick_case_task, use_usual_steps, wellbeing,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/wellbeing" => page(wellbeing), name = "server_wellbeing",
        "/dashboard/{guild_id}/wellbeing/cases/new" => post(open_new_case), name = "server_wellbeing_new_case",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/change" => post(change_case), name = "server_wellbeing_case_change",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/referent" => post(give_to_network), name = "server_wellbeing_case_referent",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/notes" => post(add_case_note), name = "server_wellbeing_case_notes",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/notes/{note_id}" => post(correct_case_note), name = "server_wellbeing_case_note",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/reply" => post(answer_reporter), name = "server_wellbeing_case_reply",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/tasks" => post(add_case_task), name = "server_wellbeing_case_tasks",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/tasks/{task_id}" => post(tick_case_task), name = "server_wellbeing_case_task",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/tasks/{task_id}/remove" => post(remove_case_task), name = "server_wellbeing_case_task_remove",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/plan" => post(apply_case_plan), name = "server_wellbeing_case_plan",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/documents" => post(add_case_document), name = "server_wellbeing_case_documents",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/documents/{document_id}/remove" => post(remove_case_document), name = "server_wellbeing_case_document_remove",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/print" => post(print_case), name = "server_wellbeing_case_print",
        "/dashboard/{guild_id}/wellbeing/cases/{case_id}/{deed}" => post(act_on_case), name = "server_wellbeing_case_action",
        "/dashboard/{guild_id}/wellbeing/network/{case_id}" => page(entrusted_case), name = "server_wellbeing_network_case",
        "/dashboard/{guild_id}/wellbeing/network/{case_id}/notes" => post(add_network_note), name = "server_wellbeing_network_notes",
        "/dashboard/{guild_id}/wellbeing/signals/{signal_id}/dismiss" => post(dismiss_signal), name = "server_wellbeing_signal_dismiss",
        "/dashboard/{guild_id}/wellbeing/profiles/{user_id}/tags" => post(tag_person), name = "server_wellbeing_person_tags",
        "/dashboard/{guild_id}/wellbeing/profiles/{user_id}/notes" => post(add_person_note), name = "server_wellbeing_person_notes",
        "/dashboard/{guild_id}/wellbeing/profiles/{user_id}/notes/{note_id}/extend" => post(extend_person_note), name = "server_wellbeing_person_note_extend",
        "/dashboard/{guild_id}/wellbeing/profiles/{user_id}/notes/{note_id}/delete" => post(delete_person_note), name = "server_wellbeing_person_note_delete",
        "/dashboard/{guild_id}/wellbeing/columns/new" => post(add_step), name = "server_wellbeing_new_step",
        "/dashboard/{guild_id}/wellbeing/columns/{column_id}" => post(rename_step), name = "server_wellbeing_step_rename",
        "/dashboard/{guild_id}/wellbeing/columns/{column_id}/remove" => post(remove_step), name = "server_wellbeing_step_remove",
        "/dashboard/{guild_id}/wellbeing/resources/line" => page(new_resource), name = "server_wellbeing_new_resource",
        "/dashboard/{guild_id}/wellbeing/resources/save" => post(save_resources), name = "server_wellbeing_resources_save",
        "/dashboard/{guild_id}/wellbeing/panel" => post(post_panel), name = "server_wellbeing_panel_post",
        "/dashboard/{guild_id}/wellbeing/custom/import" => post(import_words), name = "server_wellbeing_words_import",
        "/dashboard/{guild_id}/wellbeing/custom/crisisTasks/usual" => post(use_usual_steps), name = "server_wellbeing_words_usual_steps",
        "/dashboard/{guild_id}/wellbeing/custom/plans/{at}/line" => page(new_plan_task), name = "server_wellbeing_words_new_plan_task",
        "/dashboard/{guild_id}/wellbeing/custom/{block}" => post(save_words), name = "server_wellbeing_words_save",
        "/dashboard/{guild_id}/wellbeing/custom/{block}/line" => page(new_word), name = "server_wellbeing_words_new_line",
        "/dashboard/{guild_id}/wellbeing/access/ask" => post(ask_access), name = "server_wellbeing_access_ask",
        "/dashboard/{guild_id}/wellbeing/access/{access_id}/end" => post(end_access), name = "server_wellbeing_access_end",
        "/dashboard/{guild_id}/wellbeing/access/{access_id}/decide/{answer}" => post(decide_access), name = "server_wellbeing_access_decide",
        "/dashboard/{guild_id}/wellbeing/access-review" => post(confirm_accesses), name = "server_wellbeing_access_review_confirm",
        "/dashboard/{guild_id}/wellbeing/dissolution/cancel" => post(cancel_dissolution), name = "server_wellbeing_dissolution_cancel",
        "/dashboard/{guild_id}/wellbeing/config" => post(save_settings), name = "server_wellbeing_settings_save",
    }
}
