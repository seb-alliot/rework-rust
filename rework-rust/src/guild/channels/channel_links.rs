//! `GET /channel-links`: the bridges the server takes part in, what each
//! channel lacks to relay everything, and their traffic of the last month.
//! `GET /channel-links/other-guilds`: the servers one can be opened to.
//!
//! Opening, changing and closing a bridge stay with the bot: it relays the
//! messages and keeps the bridges in its memory.
use chrono::TimeDelta;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, tokio::task::JoinSet, utils::aliases::ADb};
use sea_orm::QueryTrait;

use super::channel_link_invites::enter;
use crate::{
    common::{name_order::place_of, response::Failure, whole_row::whole_row},
    discord::{
        DiscordError,
        api::as_bot,
        bot_rights::{self, BotRights},
        identities::{icon_of, server_icon},
        permissions::{
            ATTACH_FILES, CREATE_PUBLIC_THREADS, EMBED_LINKS, MANAGE_MESSAGES, MANAGE_WEBHOOKS,
            SEND_MESSAGES, SEND_MESSAGES_IN_THREADS, USE_EXTERNAL_EMOJIS, USE_EXTERNAL_STICKERS,
            VIEW_CHANNEL,
        },
        server::{self, Channel, Server, kind},
    },
    entities::{
        channel_link_group as group, channel_link_group_daily_stat as traffic,
        channel_link_group_member::{self as linked, ChannelLinkRelayMode},
    },
    guild::access::InGuild,
    user::guilds,
};

const DAYS: i64 = 30;
const MOST_LINES: u64 = 200_000;
/// The servers whose channels are asked for at once.
const AT_ONCE: usize = 10;

type Needed = (&'static str, u128);

const TO_RELAY: [Needed; 4] = [
    ("ViewChannel", VIEW_CHANNEL),
    ("SendMessages", SEND_MESSAGES),
    ("EmbedLinks", EMBED_LINKS),
    ("AttachFiles", ATTACH_FILES),
];
const FOR_WEBHOOKS: Needed = ("ManageWebhooks", MANAGE_WEBHOOKS);
/// The emojis and stickers of another server. A webhook has no role: Discord
/// gives it what everybody may do in the channel.
const FROM_ELSEWHERE: [Needed; 2] = [
    ("UseExternalEmojis", USE_EXTERNAL_EMOJIS),
    ("UseExternalStickers", USE_EXTERNAL_STICKERS),
];
const FOR_THREADS: [Needed; 2] = [
    ("CreatePublicThreads", CREATE_PUBLIC_THREADS),
    ("SendMessagesInThreads", SEND_MESSAGES_IN_THREADS),
];
const FOR_PINS: Needed = ("ManageMessages", MANAGE_MESSAGES);

/// A server of a bridge as Discord shows it, and what the bot may do there.
type Seen = (Arc<Option<Server>>, Option<BotRights>);

/// What a channel lacks to relay everything.
#[derive(Default)]
struct Lacks {
    bot: Vec<&'static str>,
    everyone: Vec<&'static str>,
    channel: bool,
}

/// Whether messages are written in the channel.
fn takes_messages(channel: &Channel) -> bool {
    channel.is_thread()
        || matches!(
            channel.kind,
            kind::TEXT | kind::ANNOUNCEMENT | kind::VOICE | kind::STAGE
        )
}

// Bot: channelLinkService.ts, `inspectRelayPermissions`.
fn lacks(group: &group::Model, member: &linked::Model, seen: Option<&Seen>) -> Lacks {
    // A server the bot doesn't see isn't said to miss anything.
    let Some((server, rights)) = seen else {
        return Lacks::default();
    };
    let Some(server) = (**server).as_ref() else {
        return Lacks::default();
    };
    let channel_id = member.channel_id.as_str();
    if !server.channel(channel_id).is_some_and(takes_messages) {
        return Lacks {
            channel: true,
            ..Default::default()
        };
    }

    let by_webhook = member.relay_mode == ChannelLinkRelayMode::Webhook;
    let mut needed = TO_RELAY.to_vec();
    if by_webhook {
        needed.push(FOR_WEBHOOKS);
    } else {
        needed.extend(FROM_ELSEWHERE);
    }
    if group.relay_threads {
        needed.extend(FOR_THREADS);
    }
    if group.relay_pins {
        needed.push(FOR_PINS);
    }
    let bot = rights
        .as_ref()
        .map(|rights| rights.lacks_in(server, channel_id, &needed));
    // A thread follows the channel it was opened in.
    let around = server.channel(server.channel_around(channel_id));
    let everyone = FROM_ELSEWHERE
        .iter()
        .filter(|_| by_webhook)
        .filter(|(_, permission)| {
            around.is_some_and(|channel| !server.everyone_may(channel, *permission))
        })
        .map(|(name, _)| *name)
        .collect();
    Lacks {
        bot: bot.unwrap_or_default(),
        everyone,
        channel: false,
    }
}

/// The servers of the bridges, asked together.
async fn servers_of(members: &[linked::Model]) -> HashMap<String, Seen> {
    let ids: HashSet<&str> = members
        .iter()
        .map(|member| member.guild_id.as_str())
        .collect();
    let mut answers = JoinSet::new();
    for id in ids {
        let id = id.to_string();
        answers.spawn(async move {
            let server = server::server(&id).await.ok()?;
            let rights = bot_rights::on_server(&id).await;
            Some((id, (server, rights)))
        });
    }
    let mut servers = HashMap::new();
    while let Some(answer) = answers.join_next().await {
        servers.extend(answer.ok().flatten());
    }
    servers
}

/// Messages sent from a channel, copies that arrived there, and those lost.
#[derive(Clone, Copy, Default)]
struct Counts {
    sent: i64,
    received: i64,
    failed: i64,
}

impl Counts {
    fn add(&mut self, line: &traffic::Model) {
        self.sent += i64::from(line.sent);
        self.received += i64::from(line.received);
        self.failed += i64::from(line.failed);
    }

    fn shown(self) -> Value {
        json!({ "sent": self.sent, "received": self.received, "failed": self.failed })
    }
}

/// The traffic of a bridge.
#[derive(Default)]
struct Traffic {
    whole: Counts,
    daily: Vec<i64>,
    /// Under `server:channel`.
    channels: HashMap<String, Counts>,
}

impl Traffic {
    fn shown(&self) -> Value {
        let channels: Map<String, Value> = self
            .channels
            .iter()
            .map(|(key, counts)| (key.clone(), counts.shown()))
            .collect();
        let mut shown = self.whole.shown();
        shown["daily"] = json!(self.daily);
        shown["channels"] = Value::Object(channels);
        shown
    }
}

/// The traffic of the last days, by bridge; none for one that relayed
/// nothing.
async fn traffic_of(db: &ADb, group_ids: &[&str]) -> Result<HashMap<String, Traffic>, DbErr> {
    let today = Utc::now().date_naive();
    let days: Vec<String> = (0..DAYS)
        .rev()
        .map(|back| (today - TimeDelta::days(back)).to_string())
        .collect();
    let lines = traffic::Entity::find()
        .filter(traffic::Column::GroupId.is_in(group_ids.iter().copied()))
        .filter(traffic::Column::DateKey.is_in(days.iter().map(String::as_str)))
        .limit(MOST_LINES)
        .all(db)
        .await?;

    let mut by_group: HashMap<String, Traffic> = HashMap::new();
    for line in &lines {
        let of_group = by_group.entry(line.group_id.clone()).or_default();
        of_group.daily.resize(days.len(), 0);
        of_group.whole.add(line);
        if let Some(place) = days.iter().position(|day| *day == line.date_key) {
            of_group.daily[place] += i64::from(line.sent);
        }
        let channel = format!("{}:{}", line.guild_id, line.channel_id);
        of_group.channels.entry(channel).or_default().add(line);
    }
    Ok(by_group)
}

fn shown_member(
    group: &group::Model,
    member: &linked::Model,
    guild_id: &str,
    servers: &HashMap<String, Seen>,
) -> Value {
    let seen = servers.get(&member.guild_id);
    let server = seen.and_then(|(server, _)| (**server).as_ref());
    let channel = server.and_then(|server| server.channel(&member.channel_id));
    // The bot asks for no size here.
    let icon = server
        .and_then(|server| icon_of(server, 64))
        .and_then(|address| Some(address.split_once('?')?.0.to_string()));
    let lacks = lacks(group, member, seen);
    json!({
        "id": member.id,
        "guildId": member.guild_id,
        "guildName": server.map_or(member.guild_id.as_str(), |server| server.name.as_str()),
        "guildIcon": icon,
        "channelId": member.channel_id,
        "channelName": channel.map_or(member.channel_id.as_str(), |channel| channel.name.as_str()),
        "mode": member.mode.db_value(),
        "relayMode": member.relay_mode.db_value(),
        "enabled": member.enabled,
        "isLocal": member.guild_id == guild_id,
        "missingBotPermissions": lacks.bot,
        "missingEveryonePermissions": lacks.everyone,
        "channelMissing": lacks.channel,
    })
}

/// `GET /channel-links`, the latest bridge first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    // A bridge names the servers themselves, even inside a network.
    let guild_id = member.guild_id.as_str();
    let joined = linked::Entity::find()
        .select_only()
        .column(linked::Column::GroupId)
        .filter(linked::Column::GuildId.eq(guild_id))
        .into_query();
    let groups = group::Entity::find()
        .filter(group::Column::Id.in_subquery(joined))
        .order_by_desc(group::Column::CreatedAt)
        .all(db)
        .await?;
    if groups.is_empty() {
        return Ok(Json(json!([])).into_response());
    }

    let group_ids: Vec<&str> = groups.iter().map(|group| group.id.as_str()).collect();
    let members = linked::Entity::find()
        .filter(linked::Column::GroupId.is_in(group_ids.iter().copied()))
        .order_by_asc(linked::Column::CreatedAt)
        .all(db);
    let (members, traffic) = tokio::try_join!(members, traffic_of(db, &group_ids))?;
    let servers = servers_of(&members).await;

    let groups: Vec<Value> = groups
        .iter()
        .map(|group| {
            let own: Vec<&linked::Model> = members
                .iter()
                .filter(|member| member.group_id == group.id)
                .collect();
            let remote: HashSet<&str> = own
                .iter()
                .map(|member| member.guild_id.as_str())
                .filter(|id| *id != guild_id)
                .collect();
            let channels: Vec<Value> = own
                .iter()
                .map(|member| shown_member(group, member, guild_id, &servers))
                .collect();
            let local: Vec<&Value> = channels
                .iter()
                .filter(|channel| channel["isLocal"] == json!(true))
                .collect();
            let mut shown = whole_row(group);
            shown["localMembers"] = json!(local);
            shown["members"] = json!(channels);
            shown["remoteGuildCount"] = json!(remote.len());
            // Whether the bridge writes down which copy is whose: editing,
            // deleting, reacting and pinning need it.
            shown["storesMessageMap"] = json!(
                group.relay_edits
                    || group.relay_deletes
                    || group.relay_reactions
                    || group.relay_pins
            );
            shown["stats"] = json!(traffic.get(&group.id).map(Traffic::shown));
            shown
        })
        .collect();
    Ok(Json(groups).into_response())
}

/// The text channels of a server, by name.
async fn channels_of(guild_id: &str) -> Vec<Value> {
    let path = format!("/guilds/{guild_id}/channels");
    let mut channels = match as_bot::<Vec<Channel>>(&path).await {
        Ok(channels) => channels,
        Err(error) => {
            tracing::warn!(%error, guild_id, "salons d'un serveur illisibles");
            return Vec::new();
        }
    };
    channels.retain(|channel| matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT));
    channels.sort_by_cached_key(|channel| place_of(&channel.name));
    channels
        .iter()
        .map(|channel| json!({ "id": channel.id, "name": channel.name }))
        .collect()
}

/// `GET /channel-links/other-guilds`: the servers of the bot the member
/// manages, with their text channels.
pub async fn read_other_servers(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let session = &member.session;
    let Some(token) = session.access_token() else {
        return Err(DiscordError::Refused(401).into());
    };
    let (own, of_bot) = tokio::try_join!(
        guilds::of_member(&session.user_id, &token, false),
        guilds::of_bot(),
    )?;
    let managed: HashSet<&str> = own
        .iter()
        .filter(|guild| guild.is_admin())
        .map(|guild| guild.id.as_str())
        .collect();
    let shared: Vec<&guilds::Guild> = of_bot
        .iter()
        .filter(|guild| managed.contains(guild.id.as_str()))
        .collect();

    let mut channels: HashMap<String, Vec<Value>> = HashMap::new();
    for batch in shared.chunks(AT_ONCE) {
        let mut answers = JoinSet::new();
        for guild in batch {
            let id = guild.id.clone();
            answers.spawn(async move {
                let channels = channels_of(&id).await;
                (id, channels)
            });
        }
        while let Some(answer) = answers.join_next().await {
            channels.extend(answer.ok());
        }
    }
    let servers: Vec<Value> = shared
        .iter()
        .map(|guild| {
            let icon = guild.icon.as_deref();
            json!({
                "id": guild.id,
                "name": guild.name,
                "icon": icon.map(|hash| server_icon(&guild.id, hash, 64)),
                "channels": channels.remove(&guild.id).unwrap_or_default(),
            })
        })
        .collect();
    Ok(Json(servers).into_response())
}
