//! The addresses this crate answers, under `/dashboard/{guild_id}/forms`.
use runique::prelude::*;

use super::{
    builder, change_form, change_switch, create_form, custom_forms, new_step, remove_panel,
    responses, save_panel, save_setting, save_steps,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/forms" => page(custom_forms).post(create_form), name = "server_forms",
        "/dashboard/{guild_id}/forms/panels" => post(save_panel), name = "server_form_panels",
        "/dashboard/{guild_id}/forms/panels/{panel}" => post(save_panel), name = "server_form_panel",
        "/dashboard/{guild_id}/forms/panels/{panel}/delete" => post(remove_panel), name = "server_form_panel_removal",
        "/dashboard/{guild_id}/forms/{form}/settings" => post(save_setting), name = "server_form_setting",
        "/dashboard/{guild_id}/forms/{form}/switches/{setting}/{state}" => post(change_switch), name = "server_form_switch",
        "/dashboard/{guild_id}/forms/{form}/steps" => post(save_steps), name = "server_form_steps",
        "/dashboard/{guild_id}/forms/{form}/steps/new" => page(new_step), name = "server_form_new_step",
        "/dashboard/{guild_id}/forms/{form}/change/{change}" => post(change_form), name = "server_form_change",
        "/dashboard/{guild_id}/forms/builder/{form}" => page(builder::builder).post(builder::save_content), name = "server_form_builder",
        "/dashboard/{guild_id}/forms/{form}/responses" => page(responses::responses), name = "server_form_responses",
        "/dashboard/{guild_id}/forms/{form}/responses/{tab}" => page(responses::responses), name = "server_form_responses_tab",
        "/dashboard/{guild_id}/forms/{form}/responses.csv" => page(responses::export_responses), name = "server_form_responses_export",
    }
}
