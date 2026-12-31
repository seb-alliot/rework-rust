//! One bridge between channels, and what every change of it needs.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::QueryTrait,
};

use super::{ListedBridge, group, kept_bridges, linked, servers_of, traffic::shown_member};
use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_channels::channel_link_group_member::{ChannelLinkMemberMode, ChannelLinkRelayMode};

pub struct Bridge {
    pub group: group::Model,
    /// Its channels, from the first one linked.
    pub members: Vec<linked::Model>,
}

pub(super) fn not_found(key: &str) -> Failure {
    Failure::unknown(key)
}

impl Bridge {
    pub async fn read(db: &ADb, id: &str) -> Result<Option<Self>, DbErr> {
        let Some(group) = search!(group::Entity => Id eq id).first(db).await? else {
            return Ok(None);
        };
        let members = search!(linked::Entity => GroupId eq id, asc CreatedAt)
            .all(db)
            .await?;
        Ok(Some(Self { group, members }))
    }

    /// Those the server takes part in, the latest first. A bridge names the servers
    /// themselves, even inside a network.
    pub async fn all_of(db: &ADb, guild_id: &str) -> Result<Vec<Self>, DbErr> {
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
            return Ok(Vec::new());
        }
        let group_ids: Vec<&str> = groups.iter().map(|group| group.id.as_str()).collect();
        let members = search!(linked::Entity => GroupId in (group_ids), asc CreatedAt)
            .all(db)
            .await?;
        let mut by_group: HashMap<String, Vec<linked::Model>> = HashMap::new();
        for member in members {
            let group_id = member.group_id.clone();
            by_group.entry(group_id).or_default().push(member);
        }
        let with_members = groups.into_iter().map(|group| Self {
            members: by_group.remove(&group.id).unwrap_or_default(),
            group,
        });
        Ok(with_members.collect())
    }

    /// The bridge `id`, when the server takes part in it.
    pub async fn of_server(db: &ADb, id: &str, guild_id: &str) -> Result<Self, Failure> {
        Self::read(db, id)
            .await?
            .filter(|bridge| {
                let mut members = bridge.members.iter();
                members.any(|member| member.guild_id == guild_id)
            })
            .ok_or_else(|| not_found("api.bridge_not_found"))
    }

    pub(super) fn member(&self, id: &str) -> Result<&linked::Model, Failure> {
        let found = self.members.iter().find(|member| member.id == id);
        found.ok_or_else(|| not_found("api.bridge_channel_not_found"))
    }

    /// Whether the channel is of the bridge already.
    pub fn has(&self, guild_id: &str, channel_id: &str) -> bool {
        let mut members = self.members.iter();
        members.any(|member| member.guild_id == guild_id && member.channel_id == channel_id)
    }

    /// Has the bot read the bridges of these servers again at their next message.
    pub(super) async fn forget(&self, engine: &AEngine) {
        let servers: HashSet<&str> = self
            .members
            .iter()
            .map(|member| member.guild_id.as_str())
            .collect();
        for guild_id in servers {
            kept_bridges::forget(engine, guild_id).await;
        }
    }

    /// As the pages of the server `guild_id` read it.
    pub(super) async fn shown(&self, guild_id: &str) -> Result<Value, Failure> {
        let servers = servers_of(&self.members).await;
        let members: Vec<_> = self
            .members
            .iter()
            .map(|member| shown_member(&self.group, member, guild_id, &servers))
            .collect();
        Ok(json!(ListedBridge::new(&self.group, &members)))
    }
}

/// Which way messages go through a channel, both when nothing known is sent.
pub(super) fn mode_in(sent: Option<&Value>, usual: ChannelLinkMemberMode) -> ChannelLinkMemberMode {
    match sent.and_then(Value::as_str) {
        Some("BOTH") => ChannelLinkMemberMode::Both,
        Some("SEND_ONLY") => ChannelLinkMemberMode::SendOnly,
        Some("RECEIVE_ONLY") => ChannelLinkMemberMode::ReceiveOnly,
        _ => usual,
    }
}

/// Under the name of who wrote it, unless the bot is asked to sign.
pub(super) fn relay_mode_in(sent: Option<&Value>) -> ChannelLinkRelayMode {
    match sent.and_then(Value::as_str) {
        Some("EMBED") => ChannelLinkRelayMode::Embed,
        _ => ChannelLinkRelayMode::Webhook,
    }
}

/// Refuses a server the member doesn't administer on Discord, under `not_admin`; one
/// without the bot under `absent`, when that is told apart.
pub async fn check_administers(
    guild_id: &str,
    user_id: &str,
    absent: Option<&str>,
    not_admin: &str,
) -> Result<(), Failure> {
    let not_admin = || Failure::because(StatusCode::FORBIDDEN, not_admin);
    let is_absent = || absent.map_or_else(not_admin, Failure::wrong);
    if !is_discord_id(guild_id) {
        return Err(is_absent());
    }
    // Asked first: Discord tells nothing of the members of a server without the bot.
    let server = server::server(guild_id).await?;
    let Some(server) = &*server else {
        return Err(is_absent());
    };
    let member = server::member(guild_id, user_id).await?;
    if (*member)
        .as_ref()
        .is_some_and(|member| server.is_admin(member))
    {
        Ok(())
    } else {
        Err(not_admin())
    }
}
