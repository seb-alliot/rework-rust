//! What the messages kept before this was counted hold. Nothing there tells of their
//! stickers, their polls, their forwards nor their reactions.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::DerivePartialModel,
};

use super::{
    servers::messages,
    status::{Reading, State, Status},
};
use crate::{
    asset_sources::{self, servers as own},
    content::{
        analysis::{Attachment, Posted, analyse},
        recording::{record, sightings},
    },
    waiting::{Moment, Place, Waiting},
};
use base_bot::presence;
use base_discord::server_content::server::{self, Server};
use entities_measures::message_log;

const PART: u64 = 1000;
const PAUSE: Duration = Duration::from_millis(250);
/// The name Discord gives to a voice message.
const VOICE: &str = "voice-message.ogg";

#[derive(DerivePartialModel)]
#[sea_orm(entity = "message_log::Entity")]
struct OldMessage {
    id: String,
    channel_id: String,
    author_id: String,
    content: String,
    attachments: Option<Value>,
    replied_to_author_id: Option<String>,
    edited_at: Option<NaiveDateTime>,
    created_at: NaiveDateTime,
}

/// Goes on from `next`, which was just written.
pub(super) async fn read(
    reading: &mut Reading<'_>,
    cutoff: NaiveDateTime,
    mut next: Status,
) -> Result<(), DbErr> {
    let (db, guild_id) = (reading.db, reading.guild_id);
    let Ok(guild) = guild_id.parse::<u64>() else {
        return Ok(());
    };
    loop {
        if presence::is_blocked() {
            return Ok(());
        }
        let mut part = messages(guild_id, cutoff);
        if let Some(cursor) = &next.cursor {
            part = part.filter(message_log::Column::Id.gt(cursor));
        }
        let part: Vec<OldMessage> = part
            .order_by_asc(message_log::Column::Id)
            .limit(PART)
            .into_partial_model()
            .all(db)
            .await?;
        let is_last = (part.len() as u64) < PART;
        let mut counted = Waiting::default();
        if let Some(last) = part.last() {
            next.cursor = Some(last.id.clone());
            let processed = next.processed_messages.unwrap_or(0);
            next.processed_messages = Some(processed + part.len() as i64);

            // Without them, threads and own emojis would be taken for something else.
            let Ok(server) = server::server(guild_id).await else {
                return Ok(());
            };
            let (Some(server), Some(owns)) = (&*server, own::read(guild).await) else {
                return Ok(());
            };
            for message in &part {
                add(&mut counted, message, guild, server, &owns);
            }
        }
        if is_last {
            next = next.ended(State::Completed);
        }
        if !reading.move_to(next.clone(), counted).await? {
            return Ok(());
        }
        if is_last {
            let processed = next.processed_messages;
            tracing::info!(processed, guild_id, "contenu des anciens messages lu");
            return Ok(());
        }
        tokio::time::sleep(PAUSE).await;
    }
}

fn add(
    counted: &mut Waiting,
    message: &OldMessage,
    guild: u64,
    server: &Server,
    owns: &own::Server,
) {
    let channel_id = server.channel_around(&message.channel_id);
    let ids = (channel_id.parse::<u64>(), message.author_id.parse::<u64>());
    let (Ok(channel), Ok(member)) = ids else {
        return;
    };
    let attachments = attachments(message.attachments.as_ref());
    let posted = Posted {
        content: &message.content,
        is_voice: attachments.iter().any(|file| file.name == VOICE),
        attachments,
        is_reply: message.replied_to_author_id.is_some(),
        is_in_thread: channel_id != message.channel_id,
        ..Posted::default()
    };
    let mut analysis = analyse(posted, |id| owns.has_emoji(id));
    analysis.counts.style_edited = i32::from(message.edited_at.is_some());
    asset_sources::note(sightings(&analysis, guild));
    let place = Place {
        guild,
        channel,
        member,
    };
    record(counted, analysis, place, Moment::at(message.created_at));
}

fn attachments(kept: Option<&Value>) -> Vec<Attachment> {
    let text = |file: &Value, name: &str| {
        let text = file.get(name).and_then(Value::as_str);
        text.unwrap_or_default().to_string()
    };
    let files = kept.and_then(Value::as_array).into_iter().flatten();
    files
        .filter(|file| file.is_object())
        .map(|file| Attachment {
            name: text(file, "name"),
            content_type: text(file, "contentType"),
        })
        .collect()
}
