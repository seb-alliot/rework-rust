//! Where a member stands among those of the server, in messages and in voice.
use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::activity::Day;
use crate::member_file::member_profile::{day_key, rounded};
use base::common::database::db::now;
use entities_servers::member_profile::{Column, Entity};

const MINUTE: i64 = 60;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRankingOfMember {
    pub total_ranked_members: i64,
    pub messages: Value,
    pub voice: Value,
}

pub async fn ranking_of_member(
    db: &ADb,
    data_id: &str,
    accounts: &[&str],
    daily_trend: &[Day],
    days: i64,
) -> Result<ShownRankingOfMember, DbErr> {
    // Bots and those who left aren't ranked.
    let ranked = || {
        Entity::find()
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::IsBot.eq(false))
            .filter(Column::GuildLeftAt.is_null())
    };
    let own = Entity::find()
        .select_only()
        .column_as(Column::MessageCount.sum(), "messages")
        .column_as(Column::VoiceTimeSeconds.sum(), "voice")
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.is_in(accounts.iter().copied()))
        .into_tuple::<(Option<i64>, Option<i64>)>()
        .one(db);
    let of_all = ranked()
        .select_only()
        .column_as(Column::MessageCount.sum(), "messages")
        .column_as(Column::VoiceTimeSeconds.sum(), "voice")
        .column_as(Column::Id.count(), "members")
        .into_tuple::<(Option<i64>, Option<i64>, i64)>()
        .one(db);
    let (own, of_all) = tokio::try_join!(own, of_all)?;
    let (messages, voice_seconds) = own.unwrap_or_default();
    let messages = messages.unwrap_or(0);
    let voice_minutes = rounded(voice_seconds.unwrap_or(0) as f64 / MINUTE as f64) as i64;
    let (all_messages, all_voice_seconds, members) = of_all.unwrap_or_default();

    // The rank comes from how many members are strictly ahead: the whole
    // server isn't sorted.
    let (ahead_in_messages, ahead_in_voice) = tokio::try_join!(
        ranked().filter(Column::MessageCount.gt(messages)).count(db),
        ranked()
            .filter(Column::VoiceTimeSeconds.gt(voice_minutes * MINUTE))
            .count(db),
    )?;

    let average = |total: Option<i64>| {
        if members > 0 {
            total.unwrap_or(0) as f64 / members as f64
        } else {
            0.0
        }
    };
    // The trend compares the second half of the period with the first.
    let middle = day_key((now() - TimeDelta::days(days / 2)).date());
    let sums = |value: fn(&Day) -> i64| {
        let (recent, older): (Vec<&Day>, Vec<&Day>) = daily_trend
            .iter()
            .partition(|day| day.date_key.as_str() >= middle.as_str());
        let sum = |days: Vec<&Day>| days.into_iter().map(value).sum::<i64>();
        change_in_percent(sum(recent), sum(older))
    };

    Ok(ShownRankingOfMember {
        total_ranked_members: members,
        messages: standing(
            messages,
            ahead_in_messages,
            members,
            rounded(average(all_messages)),
            sums(|day| day.messages),
        ),
        voice: standing(
            voice_minutes,
            ahead_in_voice,
            members,
            rounded(average(all_voice_seconds) / MINUTE as f64),
            sums(|day| day.voice_minutes),
        ),
    })
}

/// How much `recent` changed from `older`; nothing to compare with when both
/// are zero.
fn change_in_percent(recent: i64, older: i64) -> Option<i64> {
    if older == 0 {
        return (recent > 0).then_some(100);
    }
    Some(rounded((recent - older) as f64 / older as f64 * 100.0) as i64)
}

fn standing(
    value: i64,
    ahead: u64,
    members: i64,
    server_average: f64,
    trend: Option<i64>,
) -> Value {
    let rank = (members > 0).then_some(ahead as i64 + 1);
    // The share of the members they are level with or ahead of, never zero.
    let percentile = rank.map(|rank| {
        let share = (members - rank + 1) as f64 / members as f64 * 100.0;
        rounded(share).max(1.0) as i64
    });
    json!({
        "value": value,
        "rank": rank,
        "percentile": percentile,
        "guildAverage": server_average as i64,
        "trend": trend,
    })
}
