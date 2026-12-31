//! What a member reads before their ticket exists: that it is recorded. Then they are left the
//! time to read it.
// Bot: ticketRecordingNotice.ts.
use runique::{chrono::TimeDelta, prelude::*};

use super::countdown;
use base_database::db::now;
use base_discord::requests::messages::{Embed, Message};
use base_writing::sent_values::cut_text;
use discord_shared::{
    language::{said, said_with},
    sending::calls::Call,
};
use guild_tickets::{records::journal::PRIMARY, setup::settings::TicketSettings};

const SHORTEST_SECONDS: i32 = 5;
const LONGEST_SECONDS: i32 = 30;
const LONGEST_TEXT: usize = 4096;

/// Shows the notice in the answer the member waits for, and gives them the time to read it;
/// nothing on a server that turned it off.
pub async fn show(call: &Call, settings: &TicketSettings) {
    if !settings.ticket_recording_notice_enabled {
        return;
    }
    let lang = call.lang;
    let seconds = settings.ticket_recording_notice_seconds;
    let seconds = seconds.clamp(SHORTEST_SECONDS, LONGEST_SECONDS);
    let when = countdown(now() + TimeDelta::seconds(i64::from(seconds)));
    let own = settings.ticket_recording_notice_text.as_deref();
    let text = match own.map(str::trim).filter(|text| !text.is_empty()) {
        Some(own) => own.to_string(),
        None => ["recorded", "transcript", "usage"]
            .map(|part| said(lang, &format!("y6_notice_{part}")))
            .join("\n\n"),
    };
    let ends = said_with(lang, "y6_notice_countdown", &[("when", &when)]);
    let text = format!("{text}\n\n{ends}");
    let notice = Message::embed(Embed {
        title: said(lang, "y6_notice_title"),
        description: Some(cut_text(&text, LONGEST_TEXT).to_string()),
        color: PRIMARY,
        ..Embed::default()
    });
    if let Err(why) = call.edit_answer(&notice).await {
        tracing::warn!(%why, "avertissement d'enregistrement non affiché");
    }
    tokio::time::sleep(Duration::from_secs(u64::from(seconds.unsigned_abs()))).await;
}
