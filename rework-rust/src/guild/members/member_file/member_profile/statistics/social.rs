//! Where a member talks, and with whom.
use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use super::MOST_MESSAGES;
use crate::member_file::member_profile::{Servers, rounded};
use base::common::database::db::now;
use entities_measures::message_log as message;
use entities_servers::member_profile as profile;

/// A renamed channel takes several lines: more are read than are shown.
const CHANNEL_LINES_READ: u64 = 30;
const CHANNELS_SHOWN: usize = 10;

const MEMBERS_SHOWN: usize = 8;

struct Channel {
    id: String,
    name: String,
    messages: i64,
    /// The messages posted under the name kept: the most used one wins.
    under_name: i64,
}

/// What a member sent to another one.
#[derive(Default)]
struct Exchanges {
    mentions: u32,
    replies: u32,
}

impl Exchanges {
    fn total(&self) -> u32 {
        self.mentions + self.replies
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRelationsOfMember {
    pub top_channels: Vec<ShownTopChannel>,
    pub top_interlocutors: Vec<ListedInterlocutor>,
    pub mentions_sent: u32,
    pub replies_sent: u32,
}

pub async fn relations_of_member(
    db: &ADb,
    servers: Servers<'_>,
    accounts: &[&str],
    days: i64,
) -> Result<ShownRelationsOfMember, DbErr> {
    let posted = || {
        message::Entity::find()
            .select_only()
            .filter(message::Column::GuildId.eq(servers.own))
            .filter(message::Column::AuthorId.is_in(accounts.iter().copied()))
            .filter(message::Column::CreatedAt.gte(now() - TimeDelta::days(days)))
    };
    let channel_lines = posted()
        .columns([message::Column::ChannelId, message::Column::ChannelName])
        .column_as(message::Column::Id.count(), "messages")
        .group_by(message::Column::ChannelId)
        .group_by(message::Column::ChannelName)
        .order_by_desc(message::Column::Id.count())
        .limit(CHANNEL_LINES_READ)
        .into_tuple::<(String, String, i64)>()
        .all(db);
    let addressed = posted()
        .columns([
            message::Column::MentionedUserIds,
            message::Column::RepliedToAuthorId,
        ])
        .limit(MOST_MESSAGES)
        .into_tuple::<(Option<Vec<String>>, Option<String>)>()
        .all(db);
    let (channel_lines, addressed) = tokio::try_join!(channel_lines, addressed)?;

    let mut mentions_sent = 0_u32;
    let mut replies_sent = 0_u32;
    // The member's own accounts aren't someone they talk with.
    let mut with: HashMap<String, Exchanges> = HashMap::new();
    for (mentioned, replied_to) in addressed {
        for other in mentioned.unwrap_or_default() {
            mentions_sent += 1;
            if !accounts.contains(&other.as_str()) {
                with.entry(other).or_default().mentions += 1;
            }
        }
        if let Some(other) = replied_to.filter(|other| !other.is_empty()) {
            replies_sent += 1;
            if !accounts.contains(&other.as_str()) {
                with.entry(other).or_default().replies += 1;
            }
        }
    }
    let mut with: Vec<(String, Exchanges)> = with.into_iter().collect();
    with.sort_by(|(id, one), (other_id, other)| {
        other
            .total()
            .cmp(&one.total())
            .then_with(|| id.cmp(other_id))
    });
    with.truncate(MEMBERS_SHOWN);

    Ok(ShownRelationsOfMember {
        top_channels: top_channels(channel_lines),
        top_interlocutors: named(db, servers.data, with).await?,
        mentions_sent,
        replies_sent,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTopChannel {
    pub channel_id: String,
    pub channel_name: String,
    pub count: i64,
    pub share: u32,
}

/// The busiest channels with their share of the messages shown. A message
/// keeps the name its channel had, so a renamed channel comes in several
/// lines: they are counted as one.
fn top_channels(lines: Vec<(String, String, i64)>) -> Vec<ShownTopChannel> {
    let mut channels: Vec<Channel> = Vec::new();
    for (id, name, messages) in lines {
        let Some(known) = channels.iter_mut().find(|known| known.id == id) else {
            channels.push(Channel {
                id,
                name,
                messages,
                under_name: messages,
            });
            continue;
        };
        known.messages += messages;
        if messages > known.under_name {
            known.name = name;
            known.under_name = messages;
        }
    }
    channels.sort_by_key(|channel| std::cmp::Reverse(channel.messages));
    channels.truncate(CHANNELS_SHOWN);

    let shown: i64 = channels.iter().map(|channel| channel.messages).sum();
    channels
        .into_iter()
        .map(|channel| {
            let share = if shown > 0 {
                rounded(channel.messages as f64 / shown as f64 * 100.0) as u32
            } else {
                0
            };
            ShownTopChannel {
                channel_id: channel.id,
                channel_name: channel.name,
                count: channel.messages,
                share,
            }
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedInterlocutor {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub avatar_url: Option<String>,
    pub mentions: u32,
    pub replies: u32,
    pub total: u32,
}

/// The members talked with, under the name and picture of their profile.
async fn named(
    db: &ADb,
    data_id: &str,
    with: Vec<(String, Exchanges)>,
) -> Result<Vec<ListedInterlocutor>, DbErr> {
    type Profile = (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let profiles: Vec<Profile> = if with.is_empty() {
        Vec::new()
    } else {
        profile::Entity::find()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::DisplayName,
                profile::Column::UserTag,
                profile::Column::Username,
                profile::Column::AvatarUrl,
            ])
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::UserId.is_in(with.iter().map(|(id, _)| id.as_str())))
            .into_tuple()
            .all(db)
            .await?
    };
    let mut profiles: HashMap<String, (Option<String>, Option<String>)> = profiles
        .into_iter()
        .map(|(id, shown, tag, username, avatar)| {
            let name = [shown, tag, username]
                .into_iter()
                .flatten()
                .find(|name| !name.is_empty());
            (id, (name, avatar))
        })
        .collect();

    let members = with.into_iter().map(|(id, exchanges)| {
        let (name, avatar) = profiles.remove(&id).unwrap_or_default();
        ListedInterlocutor {
            user_id: id,
            user_tag: name,
            avatar_url: avatar,
            mentions: exchanges.mentions,
            replies: exchanges.replies,
            total: exchanges.total(),
        }
    });
    Ok(members.collect())
}
