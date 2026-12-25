//! The addresses this crate answers, under `/dashboard/{guild_id}/tutoring`.
use runique::prelude::*;

use super::{
    add_log, add_mission, add_report, change_details, change_rhythm, create, decide,
    note_objective, open_missions, remove, remove_objective, save_objective, tutoring,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/tutoring" => page(tutoring).post(create), name = "server_tutoring",
        "/dashboard/{guild_id}/tutoring/{view}" => page(tutoring), name = "server_tutoring_view",
        "/dashboard/{guild_id}/tutoring/programs/rhythm" => post(change_rhythm), name = "server_tutoring_rhythm",
        "/dashboard/{guild_id}/tutoring/programs/objectives/{item_id}" => post(save_objective), name = "server_tutoring_objective",
        "/dashboard/{guild_id}/tutoring/programs/objectives/{item_id}/delete" => post(remove_objective), name = "server_tutoring_objective_delete",
        "/dashboard/{guild_id}/tutoring/{view}/objectives/{item_id}" => post(note_objective), name = "server_tutoring_progress",
        "/dashboard/{guild_id}/tutoring/{view}/missions-list" => post(open_missions), name = "server_tutoring_missions_list",
        "/dashboard/{guild_id}/tutoring/{view}/missions" => post(add_mission), name = "server_tutoring_missions",
        "/dashboard/{guild_id}/tutoring/{view}/logs" => post(add_log), name = "server_tutoring_logs",
        "/dashboard/{guild_id}/tutoring/{view}/reports" => post(add_report), name = "server_tutoring_reports",
        "/dashboard/{guild_id}/tutoring/{view}/decision" => post(decide), name = "server_tutoring_decision",
        "/dashboard/{guild_id}/tutoring/{view}/details" => post(change_details), name = "server_tutoring_details",
        "/dashboard/{guild_id}/tutoring/{view}/delete" => post(remove), name = "server_tutoring_delete",
    }
}
