//! `GET /analytics/channel-tree`: the messages and the voice of each channel,
//! under its category, beside those of the period before.
mod channel_kinds;
mod tree;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};
use sea_orm::Condition;

use crate::{
    Asked, discord_server, enter_paid_analysis, kept_if, kept_or_read, reading::periods::Range,
};
use base::{common::web::response::Failure, discord::server_content::server::Server};
use entities_measures::{channel_daily_stat as stat, message_content_daily_stat as written};
use guild_core::access::InGuild;
use sea_query::Func;
use tree::Branch;

pub(crate) use channel_kinds::{categories, channels_inside, is_text, kind_name};
pub(crate) use tree::Tree;

const KEPT_SECONDS: u64 = 300;

/// What was sent and said in a channel, or in several.
#[derive(Clone, Copy, Default)]
pub(crate) struct Activity {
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
pub(crate) type Days = (String, String);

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
pub(crate) async fn authors(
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
            return kept_if(&nothing, answered);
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
        kept_if(&read, answered)
    })
    .await
}
