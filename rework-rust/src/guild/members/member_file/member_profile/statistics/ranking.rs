//! Where a member stands among those of the server, in messages and in voice.
use runique::chrono::TimeDelta;
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Asterisk, Func};

use super::activity::Day;
use crate::member_file::member_profile::{day_key, rounded};
use base_database::db::now;
use entities_servers::member_profile::{Column, Entity};

const MINUTE: i64 = 60;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRankingOfMember {
    pub total_ranked_members: i64,
    pub messages: Standing,
    pub voice: Standing,
}

/// What a member did, against the others.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    value: i64,
    rank: Option<i64>,
    percentile: Option<i64>,
    guild_average: i64,
    trend: Option<i64>,
}

/// The messages and the voice of all those ranked, how many they are, then how
/// many are ahead in messages and in voice.
type Ranked = (Option<i64>, Option<i64>, i64, i64, i64);

/// What the member did, and what it is worth among the others.
pub struct Places {
    messages: i64,
    voice_minutes: i64,
    all_messages: Option<i64>,
    all_voice_seconds: Option<i64>,
    members: i64,
    ahead_in_messages: i64,
    ahead_in_voice: i64,
}

impl Places {
    pub async fn of(db: &ADb, data_id: &str, accounts: &[&str]) -> Result<Self, DbErr> {
        let own = Entity::find()
            .select_only()
            .column_as(Column::MessageCount.sum(), "messages")
            .column_as(Column::VoiceTimeSeconds.sum(), "voice")
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::UserId.is_in(accounts.iter().copied()))
            .into_tuple::<(Option<i64>, Option<i64>)>()
            .one(db)
            .await?;
        let (messages, voice_seconds) = own.unwrap_or_default();
        let messages = messages.unwrap_or(0);
        let voice_minutes = rounded(voice_seconds.unwrap_or(0) as f64 / MINUTE as f64) as i64;
        let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
        let ahead_in_messages = Condition::all().add(Column::MessageCount.gt(messages));
        let ahead_in_voice =
            Condition::all().add(Column::VoiceTimeSeconds.gt(voice_minutes * MINUTE));
        // The rank comes from how many members are strictly ahead: the whole server
        // isn't sorted. Bots and those who left aren't ranked.
        let of_all: Option<Ranked> = Entity::find()
            .select_only()
            .column_as(Column::MessageCount.sum(), "messages")
            .column_as(Column::VoiceTimeSeconds.sum(), "voice")
            .column_as(Column::Id.count(), "members")
            .expr_as(count(ahead_in_messages), "ahead_in_messages")
            .expr_as(count(ahead_in_voice), "ahead_in_voice")
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::IsBot.eq(false))
            .filter(Column::GuildLeftAt.is_null())
            .into_tuple()
            .one(db)
            .await?;
        let (all_messages, all_voice_seconds, members, ahead_in_messages, ahead_in_voice) =
            of_all.unwrap_or_default();
        Ok(Self {
            messages,
            voice_minutes,
            all_messages,
            all_voice_seconds,
            members,
            ahead_in_messages,
            ahead_in_voice,
        })
    }

    /// `daily_trend` holds the last `days` days: their second half is compared
    /// with the first.
    pub fn shown(&self, daily_trend: &[Day], days: i64) -> ShownRankingOfMember {
        let members = self.members;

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
            let (mut recent, mut older) = (0, 0);
            for day in daily_trend {
                if day.date_key >= middle {
                    recent += value(day);
                } else {
                    older += value(day);
                }
            }
            change_in_percent(recent, older)
        };

        ShownRankingOfMember {
            total_ranked_members: members,
            messages: standing(
                self.messages,
                self.ahead_in_messages,
                members,
                rounded(average(self.all_messages)),
                sums(|day| day.messages),
            ),
            voice: standing(
                self.voice_minutes,
                self.ahead_in_voice,
                members,
                rounded(average(self.all_voice_seconds) / MINUTE as f64),
                sums(|day| day.voice_minutes),
            ),
        }
    }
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
    ahead: i64,
    members: i64,
    server_average: f64,
    trend: Option<i64>,
) -> Standing {
    let rank = (members > 0).then_some(ahead + 1);
    // The share of the members they are level with or ahead of, never zero.
    let percentile = rank.map(|rank| {
        let share = (members - rank + 1) as f64 / members as f64 * 100.0;
        rounded(share).max(1.0) as i64
    });
    Standing {
        value,
        rank,
        percentile,
        guild_average: server_average as i64,
        trend,
    }
}
