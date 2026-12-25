//! `GET /analytics/conversation/channel-health`: how each text channel is
//! doing, the worst first, and what could be done about it.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::channel_tree::{self, Days, is_text};
use crate::{
    Asked,
    conversation::response_times::{Waits, waits_by_channel},
    discord_server, enter_paid_analysis, kept_if, kept_or_read,
    reading::periods::{Range, day_of_key, key, moved},
    rounded,
};
use base::{
    common::{web::response::Failure, writing::format::merged},
    discord::server_content::server::Server,
};
use entities_measures::channel_daily_stat::{Column, Entity};
use guild_core::access::InGuild;

const KEPT_SECONDS: u64 = 600;
/// How far back the last message of a channel is looked for.
const DAYS_SEARCHED: i64 = 365;

/// What a channel is judged on.
struct Channel {
    messages: i64,
    messages_before: i64,
    authors: i64,
    days: i64,
    silent_days: Option<i64>,
    median_wait: Option<i64>,
    /// In percent.
    unanswered: Option<f64>,
}

impl Channel {
    fn trend(&self) -> f64 {
        if self.messages_before > 0 {
            (self.messages - self.messages_before) as f64 / self.messages_before as f64
        } else if self.messages > 0 {
            1.0
        } else {
            0.0
        }
    }

    fn by_day(&self) -> f64 {
        self.messages as f64 / self.days.max(1) as f64
    }

    /// Its state, and what to do about it.
    fn state(&self) -> (&'static str, Option<&'static str>) {
        let (trend, by_day) = (self.trend(), self.by_day());
        if self.messages == 0 && self.silent_days.is_none_or(|days| days > 30) {
            ("dead", Some("archive"))
        } else if self.messages_before >= 30 && trend <= -0.4 {
            ("declining", Some("revive"))
        } else if by_day >= 300.0 && self.authors >= 25 {
            ("saturated", Some("split"))
        } else if by_day < 2.0 {
            ("quiet", (self.messages < 10).then_some("merge"))
        } else if trend >= 0.3 {
            ("growing", None)
        } else {
            ("healthy", None)
        }
    }

    /// From 0 to 100, to sort them: a hundred messages a day, twenty authors
    /// and quick answers are the best there is.
    fn score(&self) -> f64 {
        let volume = ((1.0 + self.by_day()).log10() / 2.0).min(1.0);
        let diversity = (self.authors as f64 / 20.0).min(1.0);
        let reactivity = self
            .median_wait
            .map_or(0.5, |seconds| (1.0 - seconds as f64 / 3600.0).max(0.0));
        let answered = self.unanswered.map_or(0.5, |share| 1.0 - share / 100.0);
        let momentum = (0.5 + self.trend() / 2.0).clamp(0.0, 1.0);
        let score =
            volume * 0.3 + diversity * 0.25 + reactivity * 0.15 + answered * 0.15 + momentum * 0.15;
        rounded(score * 100.0)
    }
}

async fn messages(
    db: &ADb,
    guild_id: &str,
    (start, end): Days,
) -> Result<Vec<(String, i64)>, DbErr> {
    Entity::find()
        .select_only()
        .column(Column::ChannelId)
        .column_as(Column::MessagesCount.sum(), "messages")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(start))
        .filter(Column::DateKey.lte(end))
        .group_by(Column::ChannelId)
        .into_tuple()
        .all(db)
        .await
}

/// The last day each channel had a message.
async fn last_days(
    db: &ADb,
    guild_id: &str,
    since: String,
) -> Result<Vec<(String, String)>, DbErr> {
    Entity::find()
        .select_only()
        .column(Column::ChannelId)
        .column_as(Column::DateKey.max(), "last")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::MessagesCount.gt(0))
        .filter(Column::DateKey.gte(since))
        .group_by(Column::ChannelId)
        .into_tuple()
        .all(db)
        .await
}

/// What was found by channel, a thread counting for the channel it is in.
fn folded<T: Default>(
    server: &Server,
    found: impl IntoIterator<Item = (String, T)>,
    merge: fn(&mut T, T),
) -> HashMap<String, T> {
    let mut channels: HashMap<String, T> = HashMap::new();
    for (channel_id, value) in found {
        let around = server.channel_around(&channel_id).to_owned();
        merge(channels.entry(around).or_default(), value);
    }
    channels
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
    let cache_key = format!("guild:{guild_id}:analytics:conversation:channel-health:{start}:{end}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let (server, answered) = discord_server(guild_id).await;
        let Some(server) = (*server).as_ref() else {
            let nothing = json!({ "range": range.shown(), "channels": [] });
            return kept_if(&nothing, answered);
        };
        let (now, before, authors, last, waits) = tokio::try_join!(
            messages(db, guild_id, range.keys()),
            messages(db, guild_id, range.previous_keys()),
            channel_tree::authors(db, guild_id, range.keys()),
            last_days(db, guild_id, key(moved(range.end, -DAYS_SEARCHED))),
            waits_by_channel(db, guild_id, range.keys()),
        )?;
        let now = folded(server, now, |sum: &mut i64, one| *sum += one);
        let before = folded(server, before, |sum: &mut i64, one| *sum += one);
        // The authors of a thread are most often those of its channel.
        let authors = folded(server, authors, |most: &mut i64, one| {
            *most = one.max(*most)
        });
        let last = folded(server, last, |latest: &mut String, one| {
            if one > *latest {
                *latest = one;
            }
        });
        let waits = folded(server, waits, |sum: &mut Waits, one| *sum += one);

        let channels = server.channels.iter().filter(|channel| is_text(channel));
        let mut channels: Vec<(f64, Value)> = channels
            .map(|channel| {
                let id = channel.id.as_str();
                let last_day = last.get(id);
                let silent_days = last_day.and_then(|day| day_of_key(day));
                let waited = waits.get(id);
                let judged = Channel {
                    messages: now.get(id).copied().unwrap_or(0),
                    messages_before: before.get(id).copied().unwrap_or(0),
                    authors: authors.get(id).copied().unwrap_or(0),
                    days: range.days,
                    silent_days: silent_days.map(|day| (range.end - day).num_days()),
                    median_wait: waited.and_then(Waits::median),
                    unanswered: waited.and_then(Waits::unanswered_share),
                };
                let (state, advice) = judged.state();
                let score = if state == "dead" { 0.0 } else { judged.score() };
                let category = channel.parent_id();
                let category_name = category.and_then(|id| server.channel(id));
                let who = json!({
                    "channelId": id,
                    "name": channel.name,
                    "categoryId": category,
                    "categoryName": category_name.map(|category| category.name.as_str()),
                    "lastActiveDate": last_day,
                });
                let how = json!({
                    "messages": judged.messages,
                    "prevMessages": judged.messages_before,
                    "authors": judged.authors,
                    "days": judged.days,
                    "lastActiveDaysAgo": judged.silent_days,
                    "medianResponseSec": judged.median_wait,
                    "unansweredRate": judged.unanswered,
                    "status": state,
                    "score": score as i64,
                    "suggestion": advice,
                });
                (score, merged([who, how]))
            })
            .collect();
        channels.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        let channels: Vec<Value> = channels.into_iter().map(|(_, channel)| channel).collect();
        kept_if(
            &json!({ "range": range.shown(), "channels": channels }),
            answered,
        )
    })
    .await
}
