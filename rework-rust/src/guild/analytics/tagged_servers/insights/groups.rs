//! What the wearers of a tag do here, against the other members.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{Condition, ExprTrait};
use sea_query::{Func, extension::postgres::PgFunc};

use super::DAYS;
use crate::reading::periods::{each_day, key, moved, today};
use base_database::db::now;
use entities_measures::member_daily_stat as stat;
use entities_protection::aegis_member_daily_stat as mood;
use entities_sanctions::sanction;

const TOP_SHOWN: u64 = 10;
const SANCTION_DAYS: i64 = 90;

/// Over thirty days, ninety for the sanctions.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub members: i64,
    /// Those who wrote at least once.
    pub active: i64,
    pub messages: i64,
    pub voice_minutes: i64,
    /// The messages AegisAI read, and those it found toxic.
    pub analyzed: i64,
    pub toxic: i64,
    pub sanctions: i64,
}

impl Group {
    /// Everyone but those of `part`.
    fn without(&self, part: &Self) -> Self {
        let rest = |read: fn(&Self) -> i64| Ord::max(read(self) - read(part), 0);
        Self {
            members: rest(|group| group.members),
            active: rest(|group| group.active),
            messages: rest(|group| group.messages),
            voice_minutes: rest(|group| group.voice_minutes),
            analyzed: rest(|group| group.analyzed),
            toxic: rest(|group| group.toxic),
            sanctions: rest(|group| group.sanctions),
        }
    }
}

#[derive(Serialize)]
pub struct ActiveDay {
    pub date: String,
    pub holders: i64,
    pub others: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopHolder {
    pub user_id: String,
    pub messages: i64,
    pub voice_minutes: i64,
}

pub(super) struct Groups {
    pub holders: Group,
    pub others: Group,
    pub by_day: Vec<ActiveDay>,
    pub top: Vec<TopHolder>,
}

impl Groups {
    pub async fn of(
        db: &ADb,
        guild_id: &str,
        sanction_data_id: &str,
        holders: &[String],
        total: i64,
    ) -> Result<Self, DbErr> {
        let counted = i64::try_from(holders.len()).unwrap_or(i64::MAX);
        let ((all, all_days), (part, part_days), top) = tokio::try_join!(
            group(db, guild_id, sanction_data_id, None, total),
            group(db, guild_id, sanction_data_id, Some(holders), counted),
            most_present(db, guild_id, holders),
        )?;
        let by_day = each_day(moved(today(), 1 - DAYS), today())
            .into_iter()
            .map(|day| {
                let date = key(day);
                let holders = part_days.get(&date).copied().unwrap_or(0);
                let all = all_days.get(&date).copied().unwrap_or(0);
                ActiveDay {
                    date,
                    holders,
                    others: Ord::max(all - holders, 0),
                }
            })
            .collect();
        Ok(Self {
            others: all.without(&part),
            holders: part,
            by_day,
            top,
        })
    }
}

/// The members of `ids`, everyone without them; sent as one value, however
/// many they are.
fn among(member: Expr, ids: Option<&[String]>) -> Condition {
    match ids {
        Some(ids) => Condition::all().add(member.eq(PgFunc::any(Expr::val(ids.to_vec())))),
        None => Condition::all(),
    }
}

/// What a group did, and its messages day by day.
async fn group(
    db: &ADb,
    guild_id: &str,
    sanction_data_id: &str,
    ids: Option<&[String]>,
    members: i64,
) -> Result<(Group, HashMap<String, i64>), DbErr> {
    let since = key(moved(today(), -DAYS));
    let stats = || {
        search!(stat::Entity => GuildId eq guild_id, DateKey gte since.as_str())
            .into_select()
            .filter(among(Expr::col(stat::Column::UserId), ids))
            .select_only()
    };
    let wrote = Condition::all().add(stat::Column::MessagesCount.gt(0));
    let sums = stats()
        .column_as(stat::Column::MessagesCount.sum(), "messages")
        .column_as(stat::Column::VoiceMinutes.sum(), "voice")
        .expr_as(
            Func::count_distinct(Expr::col(stat::Column::UserId)).filter(wrote),
            "wrote",
        )
        .into_tuple::<(Option<i64>, Option<i64>, i64)>()
        .one(db);
    let days = stats()
        .column(stat::Column::DateKey)
        .column_as(stat::Column::MessagesCount.sum(), "messages")
        .group_by(stat::Column::DateKey)
        .into_tuple::<(String, i64)>()
        .all(db);
    let moods = search!(mood::Entity => GuildId eq guild_id, DateKey gte since.as_str())
        .into_select()
        .filter(among(Expr::col(mood::Column::UserId), ids))
        .select_only()
        .column_as(mood::Column::Analyzed.sum(), "analyzed")
        .column_as(mood::Column::Toxic.sum(), "toxic")
        .into_tuple::<(Option<i64>, Option<i64>)>()
        .one(db);
    let sanctioned_since = now() - TimeDelta::days(SANCTION_DAYS);
    let sanctions = search!(sanction::Entity =>
        GuildId eq sanction_data_id, CreatedAt gte sanctioned_since)
    .into_select()
    .filter(among(Expr::col(sanction::Column::TargetUserId), ids))
    .count(db);
    let (sums, days, moods, sanctions) = tokio::try_join!(sums, days, moods, sanctions)?;
    let (messages, voice, wrote) = sums.unwrap_or_default();
    let (analyzed, toxic) = moods.unwrap_or_default();
    let group = Group {
        members,
        active: wrote,
        messages: messages.unwrap_or(0),
        voice_minutes: voice.unwrap_or(0),
        analyzed: analyzed.unwrap_or(0),
        toxic: toxic.unwrap_or(0),
        sanctions: i64::try_from(sanctions).unwrap_or(i64::MAX),
    };
    Ok((group, days.into_iter().collect()))
}

async fn most_present(
    db: &ADb,
    guild_id: &str,
    holders: &[String],
) -> Result<Vec<TopHolder>, DbErr> {
    let since = key(moved(today(), -DAYS));
    let top: Vec<(String, i64, i64)> =
        search!(stat::Entity => GuildId eq guild_id, DateKey gte since)
            .into_select()
            .filter(among(Expr::col(stat::Column::UserId), Some(holders)))
            .select_only()
            .column(stat::Column::UserId)
            .column_as(stat::Column::MessagesCount.sum(), "messages")
            .column_as(stat::Column::VoiceMinutes.sum(), "voice")
            .group_by(stat::Column::UserId)
            .order_by_desc(stat::Column::MessagesCount.sum())
            .limit(TOP_SHOWN)
            .into_tuple()
            .all(db)
            .await?;
    Ok(top
        .into_iter()
        .map(|(user_id, messages, voice_minutes)| TopHolder {
            user_id,
            messages,
            voice_minutes,
        })
        .collect())
}
