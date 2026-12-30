//! What is left of a channel Discord has forgotten: its name, its category, and
//! the transcripts written in it.
use runique::prelude::*;

use super::Reading;
use crate::remembered_channels::{OF_CHANNELS, remembered};
use base_writing::format::{IsoDate, created_at_of_id};
use entities_support::transcript;
use guild_core::network::data_server_of;

const TRANSCRIPTS_SHOWN: u64 = 10;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoneChannel {
    pub name: Option<String>,
    pub category_name: Option<String>,
    pub created_at: Option<IsoDate>,
    pub transcripts: Vec<KeptTranscript>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptTranscript {
    pub id: String,
    pub created_at: IsoDate,
    pub message_count: Option<i32>,
}

pub(super) async fn read(of: Reading<'_>) -> Result<GoneChannel, DbErr> {
    let (mut known, transcripts) = tokio::try_join!(
        remembered(of.db, of.guild_id, vec![of.channel_id]),
        transcripts(of.db, of.guild_id, of.channel_id),
    )?;
    let known = known.remove(of.channel_id);
    let (name, category_name) =
        known.map_or((None, None), |known| (Some(known.name), known.parent_name));
    Ok(GoneChannel {
        name,
        category_name,
        created_at: created_at_of_id(of.channel_id).map(IsoDate),
        transcripts,
    })
}

/// The last ones, without the copies edited from them.
async fn transcripts(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
) -> Result<Vec<KeptTranscript>, DbErr> {
    let data_id = data_server_of(db, guild_id, transcript::Entity).await;
    let kept: Vec<(String, NaiveDateTime, Option<i32>)> = transcript::Entity::find()
        .select_only()
        .columns([
            transcript::Column::Id,
            transcript::Column::CreatedAt,
            transcript::Column::MessageCount,
        ])
        .filter(transcript::Column::GuildId.eq(data_id))
        .filter(transcript::Column::ChannelId.eq(channel_id))
        .filter(transcript::Column::Kind.is_in(OF_CHANNELS))
        .filter(transcript::Column::SourceId.is_null())
        .order_by_desc(transcript::Column::CreatedAt)
        .limit(TRANSCRIPTS_SHOWN)
        .into_tuple()
        .all(db)
        .await?;
    Ok(kept
        .into_iter()
        .map(|(id, created_at, message_count)| KeptTranscript {
            id,
            created_at: IsoDate(created_at),
            message_count,
        })
        .collect())
}
