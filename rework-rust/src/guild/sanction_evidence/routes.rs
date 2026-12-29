//! The addresses this crate answers.
use runique::prelude::*;

use super::{messages, transcripts};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/sanctions/reports/discord-messages" => get(messages::read), name = "sanction_evidence_messages",
        "/api/dashboard/guilds/{guild_id}/sanctions/reports/discord-transcripts" => post(transcripts::send), name = "sanction_evidence_transcripts",
    }
}
