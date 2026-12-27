//! How risky a member is: their warnings, weighted when the server weighs
//! them, their past sanctions and whether they keep being sanctioned.
use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate, TimeDelta};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Asterisk, Expr, ExprTrait, Func};

use super::Rules;
use crate::member_file::member_profile::{rounded, to_tenth};
use base_database::db::now;
use entities_sanctions::sanction::{Column, Entity, SanctionType};

/// A warning of this weight is a reminder: it stays in the member's history
/// and counts nowhere.
const REMINDER_WEIGHT: i32 = 0;

/// The sanctions read at most, the latest first.
const MOST_SANCTIONS: u64 = 500;

/// The months of the curve, this one included.
const MONTHS_SHOWN: u32 = 12;

/// What a point of warning and a heavy sanction add to the risk, which stops
/// at 100: beyond, the member's case is critical anyway.
const RISK_OF_WARN_POINT: f64 = 12.0;
const RISK_OF_HEAVY_SANCTION: f64 = 25.0;
const HIGHEST_RISK: f64 = 100.0;

/// From this many sanctions on, the member is one who starts again.
const REPEATED: usize = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Risk {
    warn_count: i64,
    warn_score: i64,
    weighting_enabled: bool,
    risk_level: u32,
    risk_label: &'static str,
    guild_average_warn_score: f64,
    sanctions_by_type: BTreeMap<&'static str, u32>,
    timeline: Vec<Month>,
    days_since_last_sanction: Option<i64>,
    is_repeat_offender: bool,
}

/// How many sanctions a month had.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Month {
    month_key: String,
    count: usize,
}

pub async fn risk_of_member(
    db: &ADb,
    data_id: &str,
    accounts: &[&str],
    rules: Rules,
) -> Result<Risk, DbErr> {
    // Archiving a warning turns it off, unless the server decided otherwise.
    let mut warns = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::TargetUserId.is_in(accounts.iter().copied()))
        .filter(Column::Kind.eq(SanctionType::Warn));
    if !rules.counts_archived_warns {
        warns = warns.filter(Column::ArchivedAt.is_null());
    }
    let real = Condition::all().add(Column::Weight.gt(REMINDER_WEIGHT));
    let mut alive = Condition::all().add(Column::Weight.is_not_null());
    if let Some(days) = rules.warns_fade_after.filter(|days| *days != 0) {
        alive = alive.add(Column::CreatedAt.gte(now() - TimeDelta::days(days.into())));
    }
    let of_member = warns
        .select_only()
        .expr_as(Func::count(Expr::col(Asterisk)).filter(real), "warns")
        .expr_as(Func::sum(Expr::col(Column::Weight)).filter(alive), "score")
        .into_tuple::<(i64, Option<i64>)>()
        .one(db);
    let sanctions = Entity::find()
        .select_only()
        .columns([Column::Kind, Column::CreatedAt])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::TargetUserId.is_in(accounts.iter().copied()))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_SANCTIONS)
        .into_tuple::<(SanctionType, NaiveDateTime)>()
        .all(db);
    let of_server = Entity::find()
        .select_only()
        .column_as(Column::Weight.sum(), "weight")
        .column_as(Expr::col(Column::TargetUserId).count_distinct(), "warned")
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Kind.eq(SanctionType::Warn))
        .filter(Column::Weight.gt(REMINDER_WEIGHT))
        .into_tuple::<(Option<i64>, i64)>()
        .one(db);
    let (of_member, sanctions, of_server) = tokio::try_join!(of_member, sanctions, of_server)?;
    let (warn_count, weighed) = of_member.unwrap_or_default();
    // Without weights, each warning is worth one point.
    let warn_score = if rules.weighs_warns {
        weighed.unwrap_or(0)
    } else {
        warn_count
    };
    let mut by_kind: BTreeMap<&'static str, u32> = BTreeMap::new();
    let mut heavy = 0_u32;
    for (kind, _) in &sanctions {
        *by_kind.entry(kind.db_value()).or_default() += 1;
        if matches!(
            kind,
            SanctionType::Ban | SanctionType::TempBan | SanctionType::Kick
        ) {
            heavy += 1;
        }
    }
    let risk = warn_score as f64 * RISK_OF_WARN_POINT + f64::from(heavy) * RISK_OF_HEAVY_SANCTION;
    let risk = rounded(risk.min(HIGHEST_RISK)) as u32;

    let days_since_last = sanctions
        .first()
        .map(|(_, date)| (now() - *date).num_days());
    let (server_weight, server_warned) = of_server.unwrap_or_default();
    let server_weight = server_weight.unwrap_or(0);
    let server_average = if server_warned > 0 {
        to_tenth(server_weight as f64 / server_warned as f64)
    } else {
        0.0
    };

    Ok(Risk {
        warn_count,
        warn_score,
        weighting_enabled: rules.weighs_warns,
        risk_level: risk,
        risk_label: label(risk),
        guild_average_warn_score: server_average,
        sanctions_by_type: by_kind,
        timeline: by_month(&sanctions, now().date()),
        days_since_last_sanction: days_since_last,
        is_repeat_offender: sanctions.len() >= REPEATED,
    })
}

/// The dashboard translates from these very words.
fn label(risk: u32) -> &'static str {
    match risk {
        75.. => "critique",
        50.. => "élevé",
        25.. => "modéré",
        _ => "faible",
    }
}

/// The sanctions of each of the last twelve months, the oldest first.
fn by_month(sanctions: &[(SanctionType, NaiveDateTime)], today: NaiveDate) -> Vec<Month> {
    let mut counts: HashMap<(i32, u32), usize> = HashMap::new();
    for (_, date) in sanctions {
        *counts.entry((date.year(), date.month())).or_default() += 1;
    }
    let this_month = today.with_day(1).unwrap_or(today);
    (0..MONTHS_SHOWN)
        .rev()
        .filter_map(|ago| this_month.checked_sub_months(Months::new(ago)))
        .map(|month| Month {
            month_key: month.format("%Y-%m").to_string(),
            count: counts
                .get(&(month.year(), month.month()))
                .copied()
                .unwrap_or_default(),
        })
        .collect()
}
