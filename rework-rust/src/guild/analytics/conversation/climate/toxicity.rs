//! The most toxic channels and members, and their curves.
use std::collections::BTreeMap;

use runique::{prelude::*, utils::aliases::ADb};

use super::{
    MOST_MEMBERS,
    mood::{Mood, counted},
};
use crate::{
    reading::periods::{Range, day_of_key, days_between},
    share,
};
use entities_protection::{aegis_hourly_stat as stat, aegis_member_daily_stat as by_member};

/// The members with the most toxic messages: who, the messages read, the
/// toxic ones, their scores added up.
pub(super) async fn most_toxic(
    db: &ADb,
    guild_id: &str,
    start: &str,
    end: &str,
) -> Result<Vec<(String, i64, i64, i64)>, DbErr> {
    use sea_query::ExprTrait;

    by_member::Entity::find()
        .select_only()
        .column(by_member::Column::UserId)
        .column_as(by_member::Column::Analyzed.sum(), "analyzed_sum")
        .column_as(by_member::Column::Toxic.sum(), "toxic_sum")
        .column_as(by_member::Column::ToxicityMilli.sum(), "toxicity_sum")
        .filter(by_member::Column::GuildId.eq(guild_id))
        .filter(by_member::Column::DateKey.gte(start))
        .filter(by_member::Column::DateKey.lte(end))
        .group_by(by_member::Column::UserId)
        .having(by_member::Column::Toxic.sum().gt(0))
        .order_by_desc(by_member::Column::Toxic.sum())
        .order_by_asc(by_member::Column::UserId)
        .limit(MOST_MEMBERS)
        .into_tuple()
        .all(db)
        .await
}

/// The toxic messages of each of the `channels`, day by day.
pub(super) async fn toxic_curves(
    db: &ADb,
    guild_id: &str,
    range: &Range,
    channels: &[(String, Mood)],
) -> Result<Vec<Vec<i64>>, DbErr> {
    let days = usize::try_from(range.days).unwrap_or(0);
    let mut curves = vec![vec![0_i64; days]; channels.len()];
    if channels.is_empty() {
        return Ok(curves);
    }
    let (start, end) = range.keys();
    let ids = channels.iter().map(|(id, _)| id.as_str());
    let rows: Vec<(String, String, i64)> = counted(guild_id, &start, &end)
        .columns([stat::Column::ChannelId, stat::Column::DateKey])
        .column_as(stat::Column::Toxic.sum(), "toxic_sum")
        .filter(stat::Column::ChannelId.is_in(ids))
        .group_by(stat::Column::ChannelId)
        .group_by(stat::Column::DateKey)
        .into_tuple()
        .all(db)
        .await?;
    let place_of: HashMap<&str, usize> = channels
        .iter()
        .enumerate()
        .map(|(place, (id, _))| (id.as_str(), place))
        .collect();
    for (channel_id, day, toxic) in rows {
        let channel = place_of.get(channel_id.as_str()).copied();
        let day = day_of_key(&day)
            .and_then(|day| usize::try_from(days_between(range.start, day) - 1).ok());
        if let (Some(channel), Some(day)) = (channel, day)
            && let Some(point) = curves[channel].get_mut(day)
        {
            *point = toxic;
        }
    }
    Ok(curves)
}

/// The messages reported, by kind and by what was decided, and the share
/// that were reported wrongly.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDetections {
    pub false_positive_rate: Option<f64>,
    pub by_kind: BTreeMap<String, i64>,
    pub by_status: BTreeMap<String, i64>,
    pub total: i64,
}

pub(super) fn of_detections(detections: Vec<(String, String, i64)>) -> ShownDetections {
    let mut by_kind: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_status: BTreeMap<String, i64> = BTreeMap::new();
    let mut total = 0;
    for (kind, status, found) in detections {
        *by_kind.entry(kind).or_default() += found;
        *by_status.entry(status).or_default() += found;
        total += found;
    }
    let of = |status: &str| by_status.get(status).copied().unwrap_or(0);
    let decided = of("CONFIRMED") + of("DISMISSED") + of("AUTO");
    ShownDetections {
        false_positive_rate: share(of("DISMISSED"), decided),
        by_kind,
        by_status,
        total,
    }
}
