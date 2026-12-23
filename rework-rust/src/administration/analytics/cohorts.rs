//! `GET /api/admin/analytics/revenue/cohorts`: of the servers that first paid
//! the same month, how many still do each month after.
use std::collections::BTreeMap;

use chrono::{Datelike, Months};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{Admin, percent};
use crate::{common::response::Failure, entities::guild_lifecycle as lifecycle};

const MOST_COHORTS: usize = 12;
/// A cohort is followed from its own month to the same one a year later.
pub(super) const LAST_PERIOD: u32 = 12;

/// A server that paid: until when, and what it pays each month.
type Payer = (Option<NaiveDateTime>, i64);

/// What is left of a cohort a month.
pub(super) struct Left {
    pub servers: i64,
    pub cents: i64,
}

pub(super) struct Cohort {
    pub month: String,
    pub servers: i64,
    pub cents: i64,
    /// `None` for the months still to come.
    pub periods: Vec<Option<Left>>,
}

fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

fn cents_of<'a>(payers: impl Iterator<Item = &'a Payer>) -> i64 {
    payers.map(|(_, cents)| cents).sum()
}

fn cohort(month: NaiveDate, payers: &[Payer], today: NaiveDate) -> Cohort {
    let periods = (0..=LAST_PERIOD).map(|period| {
        let shown = month.checked_add_months(Months::new(period))?;
        if shown > today {
            return None;
        }
        // Counted at the end of the month.
        let end = month.checked_add_months(Months::new(period + 1))?;
        let end = end.and_hms_opt(0, 0, 0)?;
        let left: Vec<&Payer> = payers
            .iter()
            .filter(|(lost_at, _)| lost_at.is_none_or(|lost_at| lost_at >= end))
            .collect();
        Some(Left {
            servers: left.len() as i64,
            cents: cents_of(left.into_iter()),
        })
    });
    Cohort {
        month: month.format("%Y-%m").to_string(),
        servers: payers.len() as i64,
        cents: cents_of(payers.iter()),
        periods: periods.collect(),
    }
}

pub(super) async fn count(db: &ADb) -> Result<Vec<Cohort>, DbErr> {
    let paid: Vec<(NaiveDateTime, Option<NaiveDateTime>, i32)> = lifecycle::Entity::find()
        .select_only()
        .columns([
            lifecycle::Column::FirstPaidAt,
            lifecycle::Column::ChurnedAt,
            lifecycle::Column::MrrCents,
        ])
        .filter(lifecycle::Column::FirstPaidAt.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let mut by_month: BTreeMap<NaiveDate, Vec<Payer>> = BTreeMap::new();
    for (paid_at, lost_at, cents) in paid {
        let month = first_of_month(paid_at.date());
        let payer = (lost_at, i64::from(cents));
        by_month.entry(month).or_default().push(payer);
    }
    let today = Utc::now().date_naive();
    let older = by_month.len().saturating_sub(MOST_COHORTS);
    let cohorts = by_month.iter().skip(older);
    Ok(cohorts
        .map(|(month, payers)| cohort(*month, payers, today))
        .collect())
}

impl Cohort {
    fn shown(&self) -> Value {
        let periods = self.periods.iter().enumerate();
        let periods: Vec<Value> = periods
            .map(|(period, left)| {
                let share = left
                    .as_ref()
                    .map(|left| percent(left.servers, self.servers));
                json!({
                    "periodIndex": period,
                    "retainedPct": share,
                    "retentionRate": share.unwrap_or(0.0),
                    "retainedMrrPct": left.as_ref().map(|left| percent(left.cents, self.cents)),
                    "activeCount": left.as_ref().map(|left| left.servers),
                    "mrrCents": left.as_ref().map(|left| left.cents),
                })
            })
            .collect();
        json!({
            "cohortMonth": self.month,
            "initialGuilds": self.servers,
            "initialMrrCents": self.cents,
            "periods": periods,
        })
    }
}

pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let cohorts = count(&engine.db).await?;
    let cohorts: Vec<Value> = cohorts.iter().map(Cohort::shown).collect();
    Ok(Json(json!({ "cohorts": cohorts })).into_response())
}
