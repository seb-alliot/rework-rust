//! The addresses this crate answers, under `/dashboard/{guild_id}/events/edit/{event_id}`.
use runique::prelude::*;

use super::{
    delete_challenge, delete_question, event_editor, import_questions, new_challenge, new_option,
    new_question, publish_event, save_challenge, save_event, save_question,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/events/edit/{event_id}" => page(event_editor).post(save_event), name = "server_event_editor",
        "/dashboard/{guild_id}/events/edit/{event_id}/publish" => post(publish_event), name = "server_event_publication",
        "/dashboard/{guild_id}/events/edit/{event_id}/questions" => post(save_question), name = "server_event_questions",
        "/dashboard/{guild_id}/events/edit/{event_id}/questions/new" => page(new_question), name = "server_event_new_question",
        "/dashboard/{guild_id}/events/edit/{event_id}/questions/option" => page(new_option), name = "server_event_new_option",
        "/dashboard/{guild_id}/events/edit/{event_id}/questions/import" => post(import_questions), name = "server_event_questions_import",
        "/dashboard/{guild_id}/events/edit/{event_id}/questions/{question_id}" => post(save_question), name = "server_event_question",
        "/dashboard/{guild_id}/events/edit/{event_id}/questions/{question_id}/delete" => post(delete_question), name = "server_event_question_removal",
        "/dashboard/{guild_id}/events/edit/{event_id}/challenges" => post(save_challenge), name = "server_event_challenges",
        "/dashboard/{guild_id}/events/edit/{event_id}/challenges/new" => page(new_challenge), name = "server_event_new_challenge",
        "/dashboard/{guild_id}/events/edit/{event_id}/challenges/{challenge_id}" => post(save_challenge), name = "server_event_challenge",
        "/dashboard/{guild_id}/events/edit/{event_id}/challenges/{challenge_id}/delete" => post(delete_challenge), name = "server_event_challenge_removal",
    }
}
