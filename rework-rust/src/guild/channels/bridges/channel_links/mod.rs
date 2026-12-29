//! `GET /channel-links`: the bridges the server takes part in, what each
//! channel lacks to relay everything, and their traffic of the last month.
//! `GET /channel-links/other-guilds`: the servers one can be opened to.
//!
//! The bot relays the messages. It keeps the bridges of a channel in Redis, where they
//! are forgotten at each change.
// Bot: channelLinks.ts, channelLinkService.ts.
pub(super) mod bridge;
pub mod changes;
mod created_channels;
pub mod linked_channels;
mod missing_permissions;
pub mod opening;
pub mod server_invitations;
mod topics;
mod traffic;

use runique::prelude::Serialize;
use runique::sea_orm::QueryTrait;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    tokio::task::JoinSet,
};

use super::channel_link_invites::enter;
use base_database::whole_row::whole_row;
use base_discord::{
    DiscordError,
    requests::api::as_bot,
    rights::bot_rights,
    server_content::server::{self, Channel, kind},
};
use base_discord_people::identities::server_icon;
use base_web::response::Failure;
use base_writing::name_order::place_of;
use entities_channels::{channel_link_group as group, channel_link_group_member as linked};
use guild_core::{access::InGuild, user::guilds};
use missing_permissions::Seen;
use traffic::{ShownMember, Traffic, shown_member, traffic_of};

/// The servers whose channels are asked for at once.
const AT_ONCE: usize = 10;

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

/// A bridge, with its columns.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedBridge<'a> {
    #[serde(flatten)]
    bridge: Value,
    local_members: Vec<&'a ShownMember<'a>>,
    members: &'a [ShownMember<'a>],
    remote_guild_count: usize,
    /// Whether the bridge writes down which copy is whose.
    stores_message_map: bool,
    /// Told in the list only, where a bridge that relayed nothing has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    stats: Option<Option<&'a Traffic>>,
}

impl<'a> ListedBridge<'a> {
    fn new(group: &group::Model, members: &'a [ShownMember<'a>]) -> Self {
        let remote: HashSet<&str> = members
            .iter()
            .filter(|member| !member.is_local)
            .map(|member| member.guild_id)
            .collect();
        Self {
            bridge: whole_row(group),
            local_members: members.iter().filter(|member| member.is_local).collect(),
            members,
            remote_guild_count: remote.len(),
            stores_message_map: needs_message_map(group),
            stats: None,
        }
    }
}

/// Editing, deleting, reacting and pinning find the copies of a message again.
fn needs_message_map(group: &group::Model) -> bool {
    group.relay_edits || group.relay_deletes || group.relay_reactions || group.relay_pins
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
    let groups = search!(group::Entity => desc CreatedAt)
        .filter(group::Column::Id.in_subquery(joined))
        .all(db)
        .await?;
    if groups.is_empty() {
        return Ok(Json(json!([])).into_response());
    }

    let group_ids: Vec<&str> = groups.iter().map(|group| group.id.as_str()).collect();
    let members = search!(linked::Entity => GroupId in (group_ids), asc CreatedAt).all(db);
    let (members, traffic) = tokio::try_join!(members, traffic_of(db, &group_ids))?;
    let servers = servers_of(&members).await;

    let mut by_group: HashMap<&str, Vec<&linked::Model>> = HashMap::new();
    for member in &members {
        by_group.entry(&member.group_id).or_default().push(member);
    }
    let shown_members: Vec<Vec<ShownMember>> = groups
        .iter()
        .map(|group| {
            let own = by_group.get(group.id.as_str()).into_iter().flatten();
            own.map(|member| shown_member(group, member, guild_id, &servers))
                .collect()
        })
        .collect();
    let groups: Vec<_> = groups
        .iter()
        .zip(&shown_members)
        .map(|(group, members)| ListedBridge {
            stats: Some(traffic.get(&group.id)),
            ..ListedBridge::new(group, members)
        })
        .collect();
    Ok(Json(groups).into_response())
}

#[derive(Serialize)]
pub struct ListedChannelOfServer {
    pub id: String,
    pub name: String,
}

/// The text channels of a server, by name.
async fn channels_of(guild_id: &str) -> Vec<ListedChannelOfServer> {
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
        .into_iter()
        .map(|channel| ListedChannelOfServer {
            id: channel.id,
            name: channel.name,
        })
        .collect()
}

#[derive(Serialize)]
pub struct ListedOtherServer<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub icon: Option<String>,
    pub channels: Vec<ListedChannelOfServer>,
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

    let mut channels: HashMap<String, Vec<_>> = HashMap::new();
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
    let servers: Vec<_> = shared
        .iter()
        .map(|guild| {
            let icon = guild.icon.as_deref();
            ListedOtherServer {
                id: &guild.id,
                name: &guild.name,
                icon: icon.map(|hash| server_icon(&guild.id, hash, 64)),
                channels: channels.remove(&guild.id).unwrap_or_default(),
            }
        })
        .collect();
    Ok(Json(servers).into_response())
}
