//! The message of an incident in the channel of the staff, closed with the decision, and
//! its thread, put away.
// Bot: reportService.ts, `freezeIncidentMessage`.
use runique::{prelude::*, translation::Lang};

use super::{
    decision::{LONGEST_NOTE, Settled},
    shown::{Look, described, shortened},
};
use base_discord::{
    requests::messages::{Message, edit, post},
    server_content::{
        channels,
        threads::{self, ThreadState},
    },
};
use base_web::response::Failure;
use guild_moderation::bot_texts::said;

const ACCEPTED: u32 = 0x57_f2_87;
const REFUSED: u32 = 0x2b_2d_31;

pub(super) async fn close(
    db: &ADb,
    settled: &Settled,
    is_anonymous: bool,
    lang: Lang,
) -> Result<(), Failure> {
    let guild_id = settled.guild_id.as_str();
    let incident = &settled.incident;
    let (verdict, color) = if settled.is_accepted {
        ("rpi_verdict_accepted", ACCEPTED)
    } else {
        ("rpi_verdict_refused", REFUSED)
    };
    let by = format!("<@{}>", settled.moderator.id);
    let mut verdict = said(lang, verdict, &[("mod", &by)]);
    if let Some(note) = incident.note.as_deref() {
        verdict.push_str(&format!("\n> {}", shortened(note, LONGEST_NOTE.into())));
    }

    let place = incident
        .channel_id
        .as_deref()
        .zip(incident.message_id.as_deref());
    if let Some((channel_id, message_id)) = place
        && channels::is_of_server(channel_id, guild_id).await?
    {
        let look = Look {
            guild_id,
            is_anonymous,
            color,
            lang,
        };
        let mut shown = described(db, incident, &look).await?;
        let decision = said(lang, "rpi_field_decision", &[]);
        shown.fields.push((decision, verdict.clone(), false));
        // Without its buttons.
        let shown = Message::embed(shown).with_components(Vec::new());
        if let Err(error) = edit(channel_id, message_id, &shown).await {
            tracing::warn!(%error, message_id, "message d'un incident non fermé");
        }
    }
    if let Some(thread_id) = incident.thread_id.as_deref()
        && let Some(thread) = channels::to_write_in(guild_id, thread_id).await?
        && thread.is_thread()
    {
        if let Err(error) = post(&thread.id, &Message::text(verdict)).await {
            tracing::warn!(%error, thread_id, "décision non écrite dans le fil de l'incident");
        }
        let archived = ThreadState {
            is_archived: Some(true),
            ..ThreadState::default()
        };
        threads::set_state(&thread.id, archived, "").await?;
    }
    Ok(())
}
