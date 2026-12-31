//! What the page of the statistics shows live. The TypeScript bot holds its WebSocket: it
//! asks for this every five seconds while someone looks, and passes it on as it is.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{
    summary_of,
    window::{MINUTES, first_of},
};
use crate::members::bots;
use base_database::db::now;
use base_discord::{
    requests::recent::{Recent, STALE_TTL},
    server_content::server,
};
use base_redis::member_directory;
use base_writing::format::iso_date;
use discord_shared::{checks::failures::Failed, module::Request, voices::voice};

/// A new name may wait that long: a server takes three questions to Discord.
const NAMES_FRESH_FOR: Duration = Duration::from_secs(60);

type Names = HashMap<String, String>;

static NAMES: LazyLock<Recent<Names>> = LazyLock::new(|| Recent::new(NAMES_FRESH_FOR, STALE_TTL));

/// As `static/components/analytics/live_panel.js` reads it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    guild_id: &'a str,
    at: String,
    since: String,
    window_minutes: i64,
    minutes: Vec<ShownMinute>,
    messages: u32,
    joins: u32,
    leaves: u32,
    authors: usize,
    per_minute: f64,
    channels: Vec<BusyChannel>,
    voice_now: u32,
    voice_channels: Vec<VoiceChannel>,
    online_now: usize,
}

#[derive(Serialize)]
struct ShownMinute {
    at: String,
    messages: u32,
    joins: u32,
    leaves: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BusyChannel {
    channel_id: String,
    name: Option<String>,
    messages: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VoiceChannel {
    channel_id: String,
    name: Option<String>,
    members: u32,
}

pub async fn on_request(request: &Request) -> Result<Value, Failed> {
    let (engine, guild_id) = (&request.engine, request.guild_id.as_str());
    let guild = guild_id
        .parse()
        .map_err(|_| Failed::Undelivered("serveur inconnu"))?;
    let at = now();
    let (summary, since) = summary_of(guild, at);
    let in_voice = members_in_voice(engine, guild_id).await;
    let voice_now = in_voice.values().sum();
    let voice_channels = first_of(in_voice);

    let names = if summary.channels.is_empty() && voice_channels.is_empty() {
        None
    } else {
        names_in(guild_id).await
    };
    let name_of = |id: &str| names.as_ref().and_then(|names| names.get(id).cloned());
    let live = member_directory::live(engine, guild_id).await;
    let online = live.presences.keys().filter(|id| !live.bots.contains(*id));
    let shown = Snapshot {
        kind: "analytics_live",
        guild_id,
        at: iso_date(&at),
        since: iso_date(&since),
        window_minutes: MINUTES,
        minutes: summary
            .minutes
            .into_iter()
            .map(|counted| ShownMinute {
                at: start_of(counted.minute),
                messages: counted.messages,
                joins: counted.joins,
                leaves: counted.leaves,
            })
            .collect(),
        messages: summary.messages,
        joins: summary.joins,
        leaves: summary.leaves,
        authors: summary.authors,
        per_minute: summary.per_minute,
        channels: summary
            .channels
            .into_iter()
            .map(|(channel, messages)| {
                let channel_id = channel.to_string();
                BusyChannel {
                    name: name_of(&channel_id),
                    channel_id,
                    messages,
                }
            })
            .collect(),
        voice_now,
        voice_channels: voice_channels
            .into_iter()
            .map(|(channel, members)| {
                let channel_id = channel.to_string();
                VoiceChannel {
                    name: name_of(&channel_id),
                    channel_id,
                    members,
                }
            })
            .collect(),
        online_now: online.count(),
    };
    Ok(json!(shown))
}

fn start_of(minute: i64) -> String {
    let start = DateTime::from_timestamp(minute * 60, 0);
    start.map_or_else(String::new, |start| iso_date(&start.naive_utc()))
}

/// How many are in each voice channel, without the bots.
async fn members_in_voice(engine: &AEngine, guild_id: &str) -> HashMap<u64, u32> {
    let places = voice::kept(|id| id == guild_id);
    let mut channels = HashMap::new();
    for (member_id, channel_id) in places.into_values().flatten() {
        let (Ok(member), Ok(channel)) = (member_id.parse(), channel_id.parse::<u64>()) else {
            continue;
        };
        if !bots::is_one(engine, guild_id, member).await {
            *channels.entry(channel).or_default() += 1;
        }
    }
    channels
}

/// The names of the channels and of the open threads; `None` when Discord doesn't answer.
async fn names_in(guild_id: &str) -> Option<Arc<Names>> {
    let asked = NAMES.get(guild_id, false, async {
        let server = server::server(guild_id).await?;
        let channels = server.iter().flat_map(|server| &server.channels);
        Ok(channels
            .map(|channel| (channel.id.clone(), channel.name.clone()))
            .collect())
    });
    asked
        .await
        .inspect_err(|error| tracing::warn!(%error, guild_id, "noms des salons illisibles"))
        .ok()
}
