//! The addresses this crate answers, under `/dashboard/{guild_id}/logs/transcripts`.
use runique::prelude::*;

use super::{
    batch_edits::change_entries,
    creation::{create, creation_window},
    export::export,
    list::transcript_list,
    shared_link::shared_transcript,
    transcripts,
    viewer::viewer,
    writes::{copy, delete_transcript, edit, post_in_channel, resync, share, unshare},
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/t/{token}" => page(shared_transcript), name = "shared_transcript_page",
        "/dashboard/{guild_id}/logs/transcripts" => page(transcripts).post(create), name = "server_logs_transcripts",
        "/dashboard/{guild_id}/logs/transcripts/list" => get(transcript_list), name = "server_logs_transcript_list",
        "/dashboard/{guild_id}/logs/transcripts/new" => get(creation_window), name = "server_logs_transcript_creation",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}" => get(viewer).post(edit), name = "server_logs_transcript",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}/copy" => post(copy), name = "server_logs_transcript_copy",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}/resync" => post(resync), name = "server_logs_transcript_resync",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}/delete" => post(delete_transcript), name = "server_logs_transcript_deletion",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}/share" => post(share), name = "server_logs_transcript_share",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}/unshare" => post(unshare), name = "server_logs_transcript_unshare",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}/post" => post(post_in_channel), name = "server_logs_transcript_post",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}/export" => get(export), name = "server_logs_transcript_export",
        "/dashboard/{guild_id}/logs/transcripts/{transcript_id}/{change}" => post(change_entries), name = "server_logs_transcript_entries",
    }
}
