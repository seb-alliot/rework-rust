//! How risky a member is: their warnings, weighted when the server weighs
//! them, their past sanctions and whether they keep being sanctioned.
use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate, TimeDelta};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Expr, ExprTrait};

use super::Rules;
use crate::member_file::member_profile::{rounded, to_tenth};
use base::common::database::db::now;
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

pub async fn risk_of_member(
    db: &ADb,
    data_id: &str,
    accounts: &[&str],
    rules: Rules,
) -> Result<Value, DbErr> {
    // Archiving a warning turns it off, unless the server decided otherwise.
    let warns = || {
        let warns = Entity::find()
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::TargetUserId.is_in(accounts.iter().copied()))
            .filter(Column::Kind.eq(SanctionType::Warn));
        if rules.counts_archived_warns {
            warns
        } else {
            warns.filter(Column::ArchivedAt.is_null())
        }
    };
    let real_warns_of_server = || {
        Entity::find()
            .select_only()
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::Kind.eq(SanctionType::Warn))
            .filter(Column::Weight.gt(REMINDER_WEIGHT))
    };

    let warn_count = warns().filter(Column::Weight.gt(REMINDER_WEIGHT)).count(db);
    let weighed = async {
        if !rules.weighs_warns {
            return Ok(None);
        }
        let mut alive = warns()
            .select_only()
            .column_as(Column::Weight.sum(), "score");
        if let Some(days) = rules.warns_fade_after.filter(|days| *days != 0) {
            alive = alive.filter(Column::CreatedAt.gte(now() - TimeDelta::days(days.into())));
        }
        let score = alive.into_tuple::<Option<i64>>().one(db).await?;
        Ok::<_, DbErr>(Some(score.flatten().unwrap_or(0)))
    };
    let sanctions = Entity::find()
        .select_only()
        .columns([Column::Kind, Column::CreatedAt])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::TargetUserId.is_in(accounts.iter().copied()))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_SANCTIONS)
        .into_tuple::<(SanctionType, NaiveDateTime)>()
        .all(db);
    let server_weight = real_warns_of_server()
        .column_as(Column::Weight.sum(), "weight")
        .into_tuple::<Option<i64>>()
        .one(db);
    let server_warned = real_warns_of_server()
        .column_as(Expr::col(Column::TargetUserId).count_distinct(), "warned")
        .into_tuple::<i64>()
        .one(db);
    let (warn_count, weighed, sanctions, server_weight, server_warned) =
        tokio::try_join!(warn_count, weighed, sanctions, server_weight, server_warned)?;

    // Without weights, each warning is worth one point.
    let warn_score = weighed.unwrap_or(warn_count as i64);
    let mut by_kind: BTreeMap<&str, u32> = BTreeMap::new();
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
    let server_weight = server_weight.flatten().unwrap_or(0);
    let server_warned = server_warned.unwrap_or(0);
    let server_average = if server_warned > 0 {
        to_tenth(server_weight as f64 / server_warned as f64)
    } else {
        0.0
    };

    Ok(json!({
        "warnCount": warn_count,
        "warnScore": warn_score,
        "weightingEnabled": rules.weighs_warns,
        "riskLevel": risk,
        "riskLabel": label(risk),
        "guildAverageWarnScore": server_average,
        "sanctionsByType": by_kind,
        "timeline": by_month(&sanctions, now().date()),
        "daysSinceLastSanction": days_since_last,
        "isRepeatOffender": sanctions.len() >= REPEATED,
    }))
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
fn by_month(sanctions: &[(SanctionType, NaiveDateTime)], today: NaiveDate) -> Vec<Value> {
    let this_month = today.with_day(1).unwrap_or(today);
    (0..MONTHS_SHOWN)
        .rev()
        .filter_map(|ago| this_month.checked_sub_months(Months::new(ago)))
        .map(|month| {
            let count = sanctions
                .iter()
                .filter(|(_, date)| (date.year(), date.month()) == (month.year(), month.month()))
                .count();
            json!({ "monthKey": month.format("%Y-%m").to_string(), "count": count })
        })
        .collect()
}
