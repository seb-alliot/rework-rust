//! `GET /analytics/channel-tree`: the messages and the voice of each channel,
//! under its category, beside those of the period before.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::Func;

use super::{Asked, discord_server, enter_paid_analysis, kept_or_read, periods::Range};
use crate::{
    common::response::Failure,
    discord::server::{Channel, Server, kind},
    entities::{channel_daily_stat as stat, message_content_daily_stat as written},
    guild::access::InGuild,
};

const KEPT_SECONDS: u64 = 300;

/// What was sent and said in a channel, or in several.
#[derive(Clone, Copy, Default)]
pub(super) struct Activity {
    pub messages: i64,
    pub voice_minutes: i64,
}

impl Activity {
    fn add(&mut self, other: Self) {
        self.messages += other.messages;
        self.voice_minutes += other.voice_minutes;
    }
}

/// The first and the last day of a period, as the counters name them.
pub(super) type Days = (String, String);

pub(super) fn is_voice(channel: &Channel) -> bool {
    matches!(channel.kind, kind::VOICE | kind::STAGE)
}

pub(super) fn is_forum(channel: &Channel) -> bool {
    matches!(channel.kind, kind::FORUM | kind::MEDIA)
}

pub(super) fn is_text(channel: &Channel) -> bool {
    is_forum(channel) || matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT)
}

pub(super) fn kind_name(channel: &Channel) -> &'static str {
    if is_voice(channel) {
        "voice"
    } else if is_forum(channel) {
        "forum"
    } else {
        "text"
    }
}

/// The channels of a category, or those without any, the voice ones last.
pub(super) fn inside<'a>(server: &'a Server, category: Option<&str>) -> Vec<&'a Channel> {
    let mut channels: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|channel| is_text(channel) || is_voice(channel))
        .filter(|channel| channel.parent_id() == category)
        .collect();
    channels.sort_by_key(|channel| (is_voice(channel), channel.position));
    channels
}

/// The categories of the server, in their order.
pub(super) fn categories(server: &Server) -> Vec<&Channel> {
    let mut categories: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|channel| channel.kind == kind::CATEGORY)
        .collect();
    categories.sort_by_key(|category| category.position);
    categories
}

async fn activity(
    db: &ADb,
    guild_id: &str,
    (start, end): Days,
) -> Result<Vec<(String, Activity)>, DbErr> {
    let sums: Vec<(String, i64, i64)> = stat::Entity::find()
        .select_only()
        .column(stat::Column::ChannelId)
        .column_as(stat::Column::MessagesCount.sum(), "messages")
        .column_as(stat::Column::VoiceMinutes.sum(), "minutes")
        .filter(stat::Column::GuildId.eq(guild_id))
        .filter(stat::Column::DateKey.gte(start))
        .filter(stat::Column::DateKey.lte(end))
        .group_by(stat::Column::ChannelId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(sums
        .into_iter()
        .map(|(channel_id, messages, voice_minutes)| {
            let activity = Activity {
                messages,
                voice_minutes,
            };
            (channel_id, activity)
        })
        .collect())
}

/// How many members wrote in each channel.
pub(super) async fn authors(
    db: &ADb,
    guild_id: &str,
    (start, end): Days,
) -> Result<HashMap<String, i64>, DbErr> {
    let counted: Vec<(String, i64)> = written::Entity::find()
        .select_only()
        .column(written::Column::ChannelId)
        .expr_as(
            Func::count_distinct(Expr::col(written::Column::UserId)),
            "authors",
        )
        .filter(written::Column::GuildId.eq(guild_id))
        .filter(written::Column::DateKey.gte(start))
        .filter(written::Column::DateKey.lte(end))
        .filter(written::Column::Messages.gt(0))
        .group_by(written::Column::ChannelId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counted.into_iter().collect())
}

/// The last day something happened in each of the `channels`.
async fn last_days(
    db: &ADb,
    guild_id: &str,
    channels: &[&str],
) -> Result<HashMap<String, String>, DbErr> {
    if channels.is_empty() {
        return Ok(HashMap::new());
    }
    let days: Vec<(String, String)> = stat::Entity::find()
        .select_only()
        .column(stat::Column::ChannelId)
        .column_as(stat::Column::DateKey.max(), "last")
        .filter(stat::Column::GuildId.eq(guild_id))
        .filter(stat::Column::ChannelId.is_in(channels.iter().copied()))
        .filter(
            Condition::any()
                .add(stat::Column::MessagesCount.gt(0))
                .add(stat::Column::VoiceMinutes.gt(0)),
        )
        .group_by(stat::Column::ChannelId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(days.into_iter().collect())
}

/// What happened in each channel, its threads with it, and in those that
/// aren't on the server any more.
fn by_channel<'a>(
    server: &'a Server,
    found: &'a [(String, Activity)],
) -> (HashMap<&'a str, Activity>, Activity) {
    let mut channels: HashMap<&str, Activity> = HashMap::new();
    let mut gone = Activity::default();
    for (channel_id, activity) in found {
        let around = match server.channel(channel_id) {
            Some(channel) if channel.is_thread() => channel.parent_id(),
            Some(channel) => Some(channel.id.as_str()),
            None => None,
        };
        match around {
            Some(id) => channels.entry(id).or_default().add(*activity),
            None => gone.add(*activity),
        }
    }
    (channels, gone)
}

/// A category with its channels, as the page shows it.
pub(super) struct Branch {
    pub id: Option<String>,
    pub name: Option<String>,
    pub now: Activity,
    pub before: Activity,
    /// The members of each channel together: one active in two counts twice.
    authors: i64,
    pub channels: Vec<Value>,
}

impl Branch {
    fn shown(self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "messages": self.now.messages,
            "voiceMinutes": self.now.voice_minutes,
            "prevMessages": self.before.messages,
            "prevVoiceMinutes": self.before.voice_minutes,
            "authors": self.authors,
            "channels": self.channels,
        })
    }
}

pub(super) struct Tree {
    total: Activity,
    gone: Activity,
    /// Only those that hold a channel; the channels without a category first.
    pub branches: Vec<Branch>,
}

impl Tree {
    pub async fn read(
        db: &ADb,
        guild_id: &str,
        server: &Server,
        range: &Range,
    ) -> Result<Self, DbErr> {
        let listed: Vec<&str> = server
            .channels
            .iter()
            .filter(|channel| is_text(channel) || is_voice(channel))
            .map(|channel| channel.id.as_str())
            .collect();
        let (now, before, authors, last) = tokio::try_join!(
            activity(db, guild_id, range.keys()),
            activity(db, guild_id, range.previous_keys()),
            authors(db, guild_id, range.keys()),
            last_days(db, guild_id, &listed),
        )?;
        let (now, gone) = by_channel(server, &now);
        let (before, _) = by_channel(server, &before);
        let mut total = gone;
        for activity in now.values() {
            total.add(*activity);
        }

        let branch = |category: Option<&Channel>| {
            let mut branch = Branch {
                id: category.map(|category| category.id.clone()),
                name: category.map(|category| category.name.clone()),
                now: Activity::default(),
                before: Activity::default(),
                authors: 0,
                channels: Vec::new(),
            };
            for channel in inside(server, category.map(|category| category.id.as_str())) {
                let id = channel.id.as_str();
                let now = now.get(id).copied().unwrap_or_default();
                let before = before.get(id).copied().unwrap_or_default();
                let authors = authors.get(id).copied().unwrap_or(0);
                branch.now.add(now);
                branch.before.add(before);
                branch.authors += authors;
                branch.channels.push(json!({
                    "id": id,
                    "name": channel.name,
                    "kind": kind_name(channel),
                    "messages": now.messages,
                    "voiceMinutes": now.voice_minutes,
                    "prevMessages": before.messages,
                    "prevVoiceMinutes": before.voice_minutes,
                    "authors": authors,
                    "lastActiveDate": last.get(id),
                }));
            }
            branch
        };
        let branches = std::iter::once(None)
            .chain(categories(server).into_iter().map(Some))
            .map(branch)
            .filter(|branch| !branch.channels.is_empty())
            .collect();
        Ok(Self {
            total,
            gone,
            branches,
        })
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let (start, end) = range.keys();
    let cache_key = format!("guild:{guild_id}:analytics:channel-tree:{start}:{end}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let (server, answered) = discord_server(guild_id).await;
        let Some(server) = (*server).as_ref() else {
            let nothing = json!({
                "range": range.shown(),
                "categories": [],
                "totals": { "messages": 0, "voiceMinutes": 0 },
                "orphan": null,
            });
            return Ok((nothing, answered));
        };
        let tree = Tree::read(db, guild_id, server, &range).await?;
        let shown = |activity: Activity| {
            json!({
                "messages": activity.messages,
                "voiceMinutes": activity.voice_minutes,
            })
        };
        let has_gone = tree.gone.messages + tree.gone.voice_minutes > 0;
        let categories: Vec<Value> = tree.branches.into_iter().map(Branch::shown).collect();
        let read = json!({
            "range": range.shown(),
            "totals": shown(tree.total),
            "orphan": has_gone.then(|| shown(tree.gone)),
            "categories": categories,
        });
        Ok((read, answered))
    })
    .await
}
