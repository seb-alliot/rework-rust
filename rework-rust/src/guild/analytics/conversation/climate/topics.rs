//! What the members talk about: the messages AegisAI sorts by topic, counted by day
//! and by channel, never by member.
use std::collections::{BTreeMap, btree_map::Entry};

use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    reading::periods::{Range, day_of_key, days_between},
    share,
};
use base_discord::server_content::server::Server;
use entities_protection::aegis_topic_daily_stat as stat;

/// The topic under which every message sorted is counted.
const ALL: &str = "_all";

/// They tell nothing of a channel.
const VAGUE: [&str; 2] = ["bavardage", "autre"];

#[derive(Serialize)]
pub struct ShownTopics<'a> {
    pub classified: i64,
    pub items: Vec<ShownTopic<'a>>,
    pub channels: Vec<ChannelTopic<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTopic<'a> {
    pub topic: &'a str,
    pub messages: i64,
    pub share: Option<f64>,
    pub previous_share: Option<f64>,
    /// Its messages, day by day.
    pub spark: Vec<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelTopic<'a> {
    pub channel_id: &'a str,
    pub name: Option<&'a str>,
    pub topic: &'a str,
}

/// The counters of the period, then those of the one before added up by topic.
pub(super) struct TopicCounts {
    /// The day, the channel, the topic and its messages.
    rows: Vec<(String, String, String, i32)>,
    before: Vec<(String, i64)>,
}

impl TopicCounts {
    pub(super) async fn read(db: &ADb, guild_id: &str, range: &Range) -> Result<Self, DbErr> {
        let within = |(start, end): (String, String)| {
            stat::Entity::find()
                .select_only()
                .filter(stat::Column::GuildId.eq(guild_id))
                .filter(stat::Column::DateKey.gte(start))
                .filter(stat::Column::DateKey.lte(end))
        };
        let rows = within(range.keys())
            .columns([
                stat::Column::DateKey,
                stat::Column::ChannelId,
                stat::Column::Topic,
                stat::Column::Messages,
            ])
            .order_by_asc(stat::Column::DateKey)
            .order_by_asc(stat::Column::ChannelId)
            .order_by_asc(stat::Column::Topic)
            .into_tuple::<(String, String, String, i32)>()
            .all(db);
        let before = within(range.previous_keys())
            .column(stat::Column::Topic)
            .column_as(stat::Column::Messages.sum(), "messages_sum")
            .group_by(stat::Column::Topic)
            .into_tuple::<(String, i64)>()
            .all(db);
        let (rows, before) = tokio::try_join!(rows, before)?;
        Ok(Self { rows, before })
    }

    /// The topics, the most frequent first, and the main one of each channel.
    pub(super) fn shown<'a>(
        &'a self,
        range: &Range,
        server: Option<&'a Server>,
    ) -> ShownTopics<'a> {
        let days = usize::try_from(range.days).unwrap_or(0);
        let before: HashMap<&str, i64> = self
            .before
            .iter()
            .map(|(topic, messages)| (topic.as_str(), *messages))
            .collect();
        let all_before = before.get(ALL).copied().unwrap_or(0);

        let mut classified = 0;
        let mut topics: BTreeMap<&str, (i64, Vec<i64>)> = BTreeMap::new();
        let mut in_channels: HashMap<(&str, &str), i64> = HashMap::new();
        let mut main: BTreeMap<&str, (&str, i64)> = BTreeMap::new();
        for (day, channel_id, topic, messages) in &self.rows {
            let (channel_id, topic) = (channel_id.as_str(), topic.as_str());
            let messages = i64::from(*messages);
            if topic == ALL {
                classified += messages;
                continue;
            }
            let (total, spark) = topics.entry(topic).or_insert_with(|| (0, vec![0; days]));
            *total += messages;
            let place = day_of_key(day)
                .and_then(|day| usize::try_from(days_between(range.start, day) - 1).ok());
            if let Some(point) = place.and_then(|place| spark.get_mut(place)) {
                *point += messages;
            }
            if VAGUE.contains(&topic) {
                continue;
            }
            let total = in_channels.entry((channel_id, topic)).or_default();
            *total += messages;
            match main.entry(channel_id) {
                Entry::Vacant(first) if *total > 0 => {
                    first.insert((topic, *total));
                }
                Entry::Occupied(mut most) if *total > most.get().1 => {
                    most.insert((topic, *total));
                }
                _ => {}
            }
        }

        let mut items: Vec<ShownTopic> = topics
            .into_iter()
            .map(|(topic, (messages, spark))| ShownTopic {
                topic,
                messages,
                share: share(messages, classified),
                previous_share: share(before.get(topic).copied().unwrap_or(0), all_before),
                spark,
            })
            .collect();
        items.sort_by_key(|item| std::cmp::Reverse(item.messages));
        let channels = main
            .into_iter()
            .map(|(channel_id, (topic, _))| ChannelTopic {
                channel_id,
                name: server
                    .and_then(|server| server.channel(channel_id))
                    .map(|channel| channel.name.as_str()),
                topic,
            })
            .collect();
        ShownTopics {
            classified,
            items,
            channels,
        }
    }
}
