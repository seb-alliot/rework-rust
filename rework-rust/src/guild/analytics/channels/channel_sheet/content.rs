//! What the channel holds: its last messages, what is pinned, its threads, and
//! the channels it is linked with.
use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::ActiveEnum;

use super::{Reading, messages::recorded};
use base_discord::{
    requests::messages,
    server_content::{
        channel_details::ChannelDetails,
        server::{self, Server, kind},
    },
};
use base_writing::{
    format::{IsoDate, created_at_of_id},
    sent_values::cut_text,
};
use entities_channels::{channel_link_group as group, channel_link_group_member as linked};
use entities_measures::message_log::{Column, Entity};

const MESSAGES_SHOWN: u64 = 20;
const PINNED_SHOWN: usize = 15;
const LONGEST_PINNED: usize = 200;
const THREADS_SHOWN: usize = 20;
const GROUPS_SHOWN: u64 = 10;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownContent {
    pub logging: Logging,
    pub recent_messages: Vec<RecentMessage>,
    pub counters: Counters,
    pub pinned: Vec<Pinned>,
    pub threads: Vec<Thread>,
    pub links: Vec<Link>,
}

#[derive(Serialize)]
pub struct Logging {
    pub available: bool,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counters {
    pub attachments: u64,
    pub bot_messages: u64,
    pub replies: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentMessage {
    pub message_id: String,
    pub author_id: String,
    pub author_name: String,
    pub author_avatar: Option<String>,
    pub content: String,
    pub created_at: IsoDate,
    pub edited_at: Option<IsoDate>,
    pub has_attachment: bool,
    pub attachments: Option<Value>,
    pub embed_count: i32,
    pub is_bot: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pinned {
    pub id: String,
    pub author_name: String,
    pub content: String,
    pub created_at: Option<IsoDate>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Thread {
    pub id: String,
    pub name: String,
    pub archived: bool,
    pub locked: bool,
    pub message_count: Option<i64>,
    pub member_count: Option<i64>,
    pub created_at: Option<IsoDate>,
}

/// One of the channels at the other end of a bridge.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub id: String,
    pub enabled: bool,
    pub direction: String,
    pub other_guild_id: String,
    pub other_channel_id: String,
    pub other_guild_name: Option<String>,
    pub other_channel_name: Option<String>,
}

pub(super) async fn read(
    of: Reading<'_>,
    is_logged: bool,
    server: Option<&Server>,
    details: Option<&ChannelDetails>,
) -> Result<ShownContent, DbErr> {
    let ((recent_messages, counters), links, pinned) = tokio::try_join!(
        async {
            if is_logged {
                told_by_messages(of).await
            } else {
                Ok(Default::default())
            }
        },
        links(of),
        async { Ok(pinned(of, details).await) },
    )?;
    let threads = server
        .into_iter()
        .flat_map(|server| &server.channels)
        .filter(|channel| channel.is_thread() && channel.parent_id() == Some(of.channel_id))
        .take(THREADS_SHOWN)
        .map(|thread| {
            let state = thread.thread_metadata.as_ref();
            Thread {
                id: thread.id.clone(),
                name: thread.name.clone(),
                archived: state.is_some_and(|state| state.archived),
                locked: state.is_some_and(|state| state.locked),
                message_count: thread.message_count,
                member_count: thread.member_count,
                created_at: created_at_of_id(&thread.id).map(IsoDate),
            }
        })
        .collect();
    Ok(ShownContent {
        logging: Logging {
            available: is_logged,
        },
        recent_messages,
        counters,
        pinned,
        threads,
        links,
    })
}

async fn told_by_messages(of: Reading<'_>) -> Result<(Vec<RecentMessage>, Counters), DbErr> {
    let (recent, attachments, bot_messages, replies) = tokio::try_join!(
        search!(Entity =>
            GuildId eq of.guild_id, ChannelId eq of.channel_id, DeletedAt isnull, desc CreatedAt)
        .limit(MESSAGES_SHOWN)
        .all(of.db),
        recorded(of)
            .filter(Column::HasAttachment.eq(true))
            .count(of.db),
        recorded(of).filter(Column::IsBot.eq(true)).count(of.db),
        recorded(of)
            .filter(Column::RepliedToAuthorId.is_not_null())
            .count(of.db),
    )?;
    let recent = recent
        .into_iter()
        .map(|message| RecentMessage {
            message_id: message.message_id,
            author_id: message.author_id,
            author_name: message.author_name,
            author_avatar: message.author_avatar,
            content: message.content,
            created_at: IsoDate(message.created_at),
            edited_at: message.edited_at.map(IsoDate),
            has_attachment: message.has_attachment,
            attachments: message.attachments,
            embed_count: message.embed_count,
            is_bot: message.is_bot,
        })
        .collect();
    let counters = Counters {
        attachments,
        bot_messages,
        replies,
    };
    Ok((recent, counters))
}

/// Nothing without the right to read them.
async fn pinned(of: Reading<'_>, details: Option<&ChannelDetails>) -> Vec<Pinned> {
    let holds_messages = details
        .is_some_and(|channel| !matches!(channel.kind, kind::CATEGORY | kind::FORUM | kind::MEDIA));
    if !holds_messages {
        return Vec::new();
    }
    let pinned = match messages::pinned(of.channel_id).await {
        Ok(pinned) => pinned,
        Err(error) => {
            tracing::debug!(%error, channel_id = of.channel_id, "messages épinglés illisibles");
            return Vec::new();
        }
    };
    pinned
        .into_iter()
        .take(PINNED_SHOWN)
        .map(|message| Pinned {
            created_at: created_at_of_id(&message.id).map(IsoDate),
            author_name: message.author.username,
            content: cut_text(&message.content, LONGEST_PINNED).to_string(),
            id: message.id,
        })
        .collect()
}

/// A bridge joins several channels: a line for each at the other end.
async fn links(of: Reading<'_>) -> Result<Vec<Link>, DbErr> {
    let own = search!(linked::Entity =>
        GuildId eq of.guild_id, ChannelId eq of.channel_id)
    .limit(GROUPS_SHOWN)
    .all(of.db)
    .await?;
    if own.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<&str> = own.iter().map(|member| member.group_id.as_str()).collect();
    let (groups, members) = tokio::try_join!(
        search!(group::Entity => Id in (ids)).all(of.db),
        search!(linked::Entity => GroupId in (ids), asc CreatedAt).all(of.db),
    )?;
    let others: Vec<&linked::Model> = members
        .iter()
        .filter(|member| !own.iter().any(|own| own.id == member.id))
        .collect();

    let mut asked = tokio::task::JoinSet::new();
    let ids: HashSet<String> = others.iter().map(|other| other.guild_id.clone()).collect();
    for id in ids {
        asked.spawn(async move {
            let server = server::server(&id).await.ok();
            (id, server)
        });
    }
    let mut servers = HashMap::new();
    while let Some(answer) = asked.join_next().await {
        if let Ok((id, Some(server))) = answer {
            servers.insert(id, server);
        }
    }

    Ok(others
        .into_iter()
        .filter_map(|other| {
            let group = groups.iter().find(|group| group.id == other.group_id)?;
            let local = own.iter().find(|own| own.group_id == group.id)?;
            let server = servers.get(&other.guild_id);
            let server = server.and_then(|server| server.as_ref().as_ref());
            let channel = server.and_then(|server| server.channel(&other.channel_id));
            Some(Link {
                id: group.id.clone(),
                enabled: group.enabled && other.enabled && local.enabled,
                direction: local.mode.to_value(),
                other_guild_id: other.guild_id.clone(),
                other_channel_id: other.channel_id.clone(),
                other_guild_name: server.map(|server| server.name.clone()),
                other_channel_name: channel.map(|channel| channel.name.clone()),
            })
        })
        .collect())
}
