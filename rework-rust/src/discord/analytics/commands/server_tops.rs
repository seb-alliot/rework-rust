//! The rankings of the picture of `/serverstats`: members, channels and emojis.
//!
//! These tables belong to each server, even in a network.
use runique::{prelude::*, translation::Lang};

use base_bot::told::analytics::{Line, ServerTops};
use base_discord::{
    rights::permissions::VIEW_CHANNEL,
    server_content::{
        expressions::{self, Emoji},
        server::{Channel, Server, kind},
    },
};
use base_discord_people::identities::{self, Identity};
use base_writing::format::grouped_number;
use discord_shared::checks::failures::Failed;
use entities_measures::{
    channel_daily_stat as channel, content_item_daily_stat as item, member_daily_stat as member,
};

const SHOWN: usize = 3;
/// An emoji taken away stays in the statistics: the first of these still there are shown.
const EMOJIS_TRIED: u64 = 20;
const AVATAR_SIZE: u16 = 128;

/// What is counted, and how much of it.
type Total = (String, Option<i64>);

/// The rankings since the day `since`, for everybody who reads the channel `shown_in`.
pub async fn read(
    db: &ADb,
    guild_id: &str,
    server: Option<&Server>,
    since: &str,
    shown_in: Option<&str>,
    lang: Lang,
) -> Result<ServerTops, Failed> {
    let (writers, speakers, written_in, spoken_in, emojis) = tokio::try_join!(
        members(db, guild_id, since, member::Column::MessagesCount),
        members(db, guild_id, since, member::Column::VoiceMinutes),
        channels(db, guild_id, since, channel::Column::MessagesCount),
        channels(db, guild_id, since, channel::Column::VoiceMinutes),
        emojis(db, guild_id, since),
    )?;
    let ids = writers.iter().chain(&speakers).map(|(id, _)| id.as_str());
    let ids = identities::once_each(ids);
    let known = identities::of_members(db, guild_id, &ids, AVATAR_SIZE).await?;

    let there = still_there(guild_id, &emojis).await;

    let count = |total: i64| grouped_number(total, lang.code());
    let channel_lines = |totals: &[(String, i64)], write: &dyn Fn(i64) -> String| {
        server.map_or_else(Vec::new, |server| {
            lines_of_channels(server, shown_in, totals, write)
        })
    };
    Ok(ServerTops {
        message_members: lines_of_members(&writers, &known, &count),
        message_channels: channel_lines(&written_in, &count),
        voice_members: lines_of_members(&speakers, &known, &duration),
        voice_channels: channel_lines(&spoken_in, &duration),
        emojis: lines_of_emojis(&emojis, &there, &count),
    })
}

/// Those that count for something.
fn counted(totals: Vec<Total>) -> Vec<(String, i64)> {
    let totals = totals.into_iter();
    totals
        .filter_map(|(id, total)| Some((id, total.filter(|total| *total > 0)?)))
        .collect()
}

async fn members(
    db: &ADb,
    guild_id: &str,
    since: &str,
    figure: member::Column,
) -> Result<Vec<(String, i64)>, DbErr> {
    let first = search!(member::Entity => GuildId eq guild_id, DateKey gte since)
        .into_select()
        .select_only()
        .column(member::Column::UserId)
        .column_as(figure.sum(), "total")
        .group_by(member::Column::UserId)
        .order_by_desc(figure.sum())
        .limit(SHOWN as u64)
        .into_tuple::<Total>()
        .all(db)
        .await?;
    Ok(counted(first))
}

/// All of them: which may be shown is only known afterwards.
async fn channels(
    db: &ADb,
    guild_id: &str,
    since: &str,
    figure: channel::Column,
) -> Result<Vec<(String, i64)>, DbErr> {
    let all = search!(channel::Entity => GuildId eq guild_id, DateKey gte since)
        .into_select()
        .select_only()
        .column(channel::Column::ChannelId)
        .column_as(figure.sum(), "total")
        .group_by(channel::Column::ChannelId)
        .order_by_desc(figure.sum())
        .into_tuple::<Total>()
        .all(db)
        .await?;
    Ok(counted(all))
}

async fn emojis(db: &ADb, guild_id: &str, since: &str) -> Result<Vec<(String, i64)>, DbErr> {
    let kinds = ["emoji_guild", "reaction_guild"];
    // Each use is written twice: for its channel, then for its member. The first only.
    let used = search!(item::Entity =>
        GuildId eq guild_id, DateKey gte since, Kind in (kinds), UserId eq "")
    .into_select()
    .select_only()
    .column(item::Column::Key)
    .column_as(item::Column::Count.sum(), "total")
    .group_by(item::Column::Key)
    .order_by_desc(item::Column::Count.sum())
    .limit(EMOJIS_TRIED)
    .into_tuple::<Total>()
    .all(db)
    .await?;
    Ok(counted(used))
}

fn lines_of_members(
    totals: &[(String, i64)],
    known: &HashMap<String, Identity>,
    write: &dyn Fn(i64) -> String,
) -> Vec<Line> {
    let lines = totals.iter().map(|(user_id, total)| {
        let (name, picture) = identities::name_and_picture(known, user_id);
        Line {
            label: name.unwrap_or(user_id).to_string(),
            value: write(*total),
            avatar_url: picture.map(str::to_string),
            progress: None,
        }
    });
    lines.collect()
}

fn lines_of_channels(
    server: &Server,
    shown_in: Option<&str>,
    totals: &[(String, i64)],
    write: &dyn Fn(i64) -> String,
) -> Vec<Line> {
    let audience = shown_in
        .and_then(|id| server.channel(id))
        .and_then(|channel| ruling(server, channel));
    let shown: Vec<(&str, i64)> = totals
        .iter()
        .filter_map(|(id, total)| Some((server.channel(id)?, *total)))
        .filter(|(channel, _)| is_listable(server, channel, audience))
        .map(|(channel, total)| (channel.name.as_str(), total))
        .take(SHOWN)
        .collect();
    let most = shown.first().map_or(1, |(_, total)| *total);
    let lines = shown.into_iter().map(|(name, total)| Line {
        label: format!("#{name}"),
        value: write(total),
        avatar_url: None,
        progress: Some(total as f64 / most as f64),
    });
    lines.collect()
}

/// The picture is public: a channel is named there only when everybody sees it, or when it
/// has the same readers as the `audience`, the channel of the command.
fn is_listable(server: &Server, channel: &Channel, audience: Option<&Channel>) -> bool {
    // Its few members are the only ones to know of it.
    if channel.kind == kind::PRIVATE_THREAD {
        return false;
    }
    let Some(channel) = ruling(server, channel) else {
        return false;
    };
    server.is_open(channel)
        || audience.is_some_and(|audience| {
            audience.named_for(VIEW_CHANNEL) == channel.named_for(VIEW_CHANNEL)
        })
}

/// The channel whose rules apply: a thread has none of its own.
fn ruling<'a>(server: &'a Server, channel: &'a Channel) -> Option<&'a Channel> {
    if channel.is_thread() {
        server.channel(channel.parent_id()?)
    } else {
        Some(channel)
    }
}

/// The emojis of the server, when any was `used`.
async fn still_there(guild_id: &str, used: &[(String, i64)]) -> Vec<Emoji> {
    if used.is_empty() {
        return Vec::new();
    }
    expressions::emojis(guild_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "emojis du serveur illisibles");
        Vec::new()
    })
}

fn lines_of_emojis(
    totals: &[(String, i64)],
    there: &[Emoji],
    write: &dyn Fn(i64) -> String,
) -> Vec<Line> {
    let lines = totals.iter().filter_map(|(id, total)| {
        let emoji = there.iter().find(|emoji| emoji.id == *id)?;
        Some(Line {
            label: emoji.name.clone(),
            value: write(*total),
            // Still, even for one that moves.
            avatar_url: Some(format!("{}/emojis/{id}.png?size=64", identities::IMAGES)),
            progress: None,
        })
    });
    lines.take(SHOWN).collect()
}

/// `45 min`, `3 h 07`, `120 h`: past a hundred hours, the minutes say nothing any more.
fn duration(minutes: i64) -> String {
    let hours = minutes / 60;
    match hours {
        0 => format!("{minutes} min"),
        1..100 => format!("{hours} h {:02}", minutes % 60),
        _ => format!("{hours} h"),
    }
}
