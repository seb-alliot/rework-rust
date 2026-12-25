//! What the bridges relayed over the last month.
use chrono::TimeDelta;
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::missing_permissions::{Seen, lacks};
use base::discord::people::identities::icon_of;
use entities_channels::{
    channel_link_group as group, channel_link_group_daily_stat as traffic,
    channel_link_group_member as linked,
};

const DAYS: i64 = 30;

const MOST_LINES: u64 = 200_000;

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

    pub(super) fn shown(self) -> Value {
        json!({ "sent": self.sent, "received": self.received, "failed": self.failed })
    }
}

/// The traffic of a bridge.
#[derive(Default)]
pub(super) struct Traffic {
    whole: Counts,
    daily: Vec<i64>,
    /// Under `server:channel`.
    channels: HashMap<String, Counts>,
}

impl Traffic {
    pub(super) fn shown(&self) -> Value {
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
pub(super) async fn traffic_of(
    db: &ADb,
    group_ids: &[&str],
) -> Result<HashMap<String, Traffic>, DbErr> {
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

pub(super) fn shown_member(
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
