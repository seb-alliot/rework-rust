//! What the bridges relayed over the last month.
use chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::missing_permissions::{Seen, lacks};
use base_discord_people::identities::icon_of;
use entities_channels::{
    channel_link_group as group, channel_link_group_daily_stat as traffic,
    channel_link_group_member as linked,
};

const DAYS: i64 = 30;

const MOST_LINES: u64 = 200_000;

/// What a channel of a bridge relayed in a day.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "traffic::Entity")]
struct Line {
    group_id: String,
    guild_id: String,
    channel_id: String,
    date_key: String,
    sent: i32,
    received: i32,
    failed: i32,
}

/// Messages sent from a channel, copies that arrived there, and those lost.
#[derive(Clone, Copy, Default, Serialize)]
struct Counts {
    sent: i64,
    received: i64,
    failed: i64,
}

impl Counts {
    fn add(&mut self, line: &Line) {
        self.sent += i64::from(line.sent);
        self.received += i64::from(line.received);
        self.failed += i64::from(line.failed);
    }
}

/// The traffic of a bridge.
#[derive(Default, Serialize)]
pub(super) struct Traffic {
    #[serde(flatten)]
    whole: Counts,
    daily: Vec<i64>,
    /// Under `server:channel`.
    channels: HashMap<String, Counts>,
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
        .into_partial_model::<Line>()
        .all(db)
        .await?;

    let mut by_group: HashMap<String, Traffic> = HashMap::new();
    for line in &lines {
        let of_group = by_group.entry(line.group_id.clone()).or_default();
        of_group.daily.resize(days.len(), 0);
        of_group.whole.add(line);
        if let Ok(place) = days.binary_search(&line.date_key) {
            of_group.daily[place] += i64::from(line.sent);
        }
        let channel = format!("{}:{}", line.guild_id, line.channel_id);
        of_group.channels.entry(channel).or_default().add(line);
    }
    Ok(by_group)
}

/// A channel of a bridge.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownMember<'a> {
    id: &'a str,
    pub(super) guild_id: &'a str,
    guild_name: &'a str,
    guild_icon: Option<String>,
    channel_id: &'a str,
    channel_name: &'a str,
    mode: &'static str,
    relay_mode: &'static str,
    enabled: bool,
    pub(super) is_local: bool,
    missing_bot_permissions: Vec<&'static str>,
    missing_everyone_permissions: Vec<&'static str>,
    channel_missing: bool,
}

pub(super) fn shown_member<'a>(
    group: &group::Model,
    member: &'a linked::Model,
    guild_id: &str,
    servers: &'a HashMap<String, Seen>,
) -> ShownMember<'a> {
    let seen = servers.get(&member.guild_id);
    let server = seen.and_then(|(server, _)| (**server).as_ref());
    let channel = server.and_then(|server| server.channel(&member.channel_id));
    // The bot asks for no size here.
    let icon = server
        .and_then(|server| icon_of(server, 64))
        .and_then(|address| Some(address.split_once('?')?.0.to_string()));
    let lacks = lacks(group, member, seen);
    ShownMember {
        id: &member.id,
        guild_id: &member.guild_id,
        guild_name: server.map_or(&member.guild_id, |server| &server.name),
        guild_icon: icon,
        channel_id: &member.channel_id,
        channel_name: channel.map_or(&member.channel_id, |channel| &channel.name),
        mode: member.mode.db_value(),
        relay_mode: member.relay_mode.db_value(),
        enabled: member.enabled,
        is_local: member.guild_id == guild_id,
        missing_bot_permissions: lacks.bot,
        missing_everyone_permissions: lacks.everyone,
        channel_missing: lacks.channel,
    }
}
