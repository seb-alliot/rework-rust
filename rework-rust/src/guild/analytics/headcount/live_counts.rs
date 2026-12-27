//! `GET /api/dashboard/guilds/{guild_id}/members/live-counts`: how many
//! members are there at this moment, and how. The bot keeps who is online, in
//! voice and a bot in Redis; Discord gives the size of the server.
use runique::{prelude::*, utils::aliases::ADb};

use base_cache::member_directory;
use base_discord::server_content::server;
use base_discord_people::presence_status::PresenceStatus;
use base_web::response::Failure;
use entities_servers::member_profile::{Column, Entity};
use guild_core::{access::InGuild, network::data_server};

/// Only humans are counted, except in `total_members` and `bots_count`.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveCounts {
    total_members: i64,
    online_now: i64,
    idle_now: i64,
    dnd_now: i64,
    voice_now: i64,
    bots_count: i64,
}

/// The same under the names the statistics give them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownLiveCounts {
    pub total_members: i64,
    pub online_members: i64,
    pub idle_members: i64,
    pub dnd_members: i64,
    pub voice_connected: i64,
    pub bots_count: i64,
    pub humans_count: i64,
}

impl LiveCounts {
    pub fn shown(&self) -> ShownLiveCounts {
        ShownLiveCounts {
            total_members: self.total_members,
            online_members: self.online_now,
            idle_members: self.idle_now,
            dnd_members: self.dnd_now,
            voice_connected: self.voice_now,
            bots_count: self.bots_count,
            humans_count: self.total_members - self.bots_count,
        }
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    crate::enter(&engine.db, &member).await?;
    let counts = counted(&engine, &member.guild_id).await?;
    Ok(Json(counts).into_response())
}

/// All zero on a server the bot isn't in.
pub async fn counted(engine: &AEngine, guild_id: &str) -> Result<LiveCounts, DbErr> {
    let (server, live) = tokio::join!(
        server::server(guild_id),
        member_directory::live(engine, guild_id),
    );
    let (size, estimated) = match server.as_deref() {
        Ok(None) => return Ok(LiveCounts::default()),
        Ok(Some(server)) => (server.member_count, server.presence_count),
        Err(error) => {
            tracing::warn!(%error, guild_id, "taille du serveur illisible sur Discord");
            (None, None)
        }
    };
    let total_members = match size {
        Some(size) => size,
        None => known_members(&engine.db, guild_id).await?,
    };

    let is_human = |user_id: &String| !live.bots.contains(user_id);
    let humans = |wanted: PresenceStatus| {
        let found = live
            .presences
            .iter()
            .filter(|(user_id, status)| **status == wanted && is_human(user_id));
        count_as_number(found.count())
    };
    let mut online_now = humans(PresenceStatus::Online);
    // Nobody online on a server of some size: rather Discord's estimate.
    if online_now == 0 && total_members > 1 {
        online_now = estimated.unwrap_or(0);
    }
    Ok(LiveCounts {
        total_members,
        online_now,
        idle_now: humans(PresenceStatus::Idle),
        dnd_now: humans(PresenceStatus::DoNotDisturb),
        voice_now: count_as_number(live.in_voice.iter().filter(|id| is_human(id)).count()),
        bots_count: count_as_number(live.bots.len()),
    })
}

/// The members the database holds on the server, for when Discord is silent.
async fn known_members(db: &ADb, guild_id: &str) -> Result<i64, DbErr> {
    let count = Entity::find()
        .filter(Column::GuildId.eq(data_server(db, guild_id).await))
        .filter(Column::GuildLeftAt.is_null())
        .count(db)
        .await?;
    Ok(i64::try_from(count).unwrap_or(i64::MAX))
}

fn count_as_number(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}
