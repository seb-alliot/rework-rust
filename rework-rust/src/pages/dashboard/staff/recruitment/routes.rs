//! The addresses this crate answers, under `/dashboard/{guild_id}/recruitment`.
use runique::prelude::*;

use super::{
    accept, approve, change_settings, create_form, export, fail_candidature, pass_candidature,
    recruitment, reject, remove, remove_form, renew_key, write_notes,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/recruitment" => page(recruitment), name = "server_recruitment",
        "/dashboard/{guild_id}/recruitment/candidatures.csv" => page(export::csv), name = "server_recruitment_csv",
        "/dashboard/{guild_id}/recruitment/candidatures.json" => page(export::json), name = "server_recruitment_json",
        "/dashboard/{guild_id}/recruitment/settings" => post(change_settings), name = "server_recruitment_settings",
        "/dashboard/{guild_id}/recruitment/google-forms" => post(create_form), name = "server_recruitment_google_forms",
        "/dashboard/{guild_id}/recruitment/google-forms/{form_id}/key" => post(renew_key), name = "server_recruitment_renew_key",
        "/dashboard/{guild_id}/recruitment/google-forms/{form_id}/delete" => post(remove_form), name = "server_recruitment_remove_form",
        "/dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/approve" => post(approve), name = "server_recruitment_approve",
        "/dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/reject" => post(reject), name = "server_recruitment_reject",
        "/dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/pass" => post(pass_candidature), name = "server_recruitment_pass",
        "/dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/accept" => post(accept), name = "server_recruitment_accept",
        "/dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/fail" => post(fail_candidature), name = "server_recruitment_fail",
        "/dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/notes" => post(write_notes), name = "server_recruitment_write_notes",
        "/dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/delete" => post(remove), name = "server_recruitment_remove",
    }
}
