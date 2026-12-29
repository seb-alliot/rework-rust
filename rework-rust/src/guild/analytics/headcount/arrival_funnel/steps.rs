//! What the newcomers did after their arrival.
use runique::chrono::TimeDelta;
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::Func;

use super::{Arrival, among};
use crate::{
    median,
    reading::periods::{Range, day_of_key, key, moved, today},
};
use entities_measures::member_daily_stat as stat;

/// Who left within so many days didn't stay.
const SETTLED_DAYS: i64 = 7;
/// The days after the arrival a member is looked for active in, both included.
const WEEK_LATER: (i64, i64) = (7, 13);
const MONTH_LATER: (i64, i64) = (30, 44);

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Steps {
    pub joined: usize,
    pub stayed: usize,
    pub first_message: usize,
    /// Those who came long enough ago to tell: the others would lower the
    /// share of the last days.
    pub eligible7: usize,
    pub active7: usize,
    pub eligible30: usize,
    pub active30: usize,
    pub median_days_to_first_message: Option<f64>,
}

/// What the newcomers did since the period started.
pub(super) struct Done {
    first_message: HashMap<String, NaiveDate>,
    active_days: HashMap<String, Vec<NaiveDate>>,
}

impl Done {
    pub async fn by(
        db: &ADb,
        guild_id: &str,
        range: &Range,
        ids: &[String],
    ) -> Result<Self, DbErr> {
        if ids.is_empty() {
            return Ok(Self {
                first_message: HashMap::new(),
                active_days: HashMap::new(),
            });
        }
        let of_newcomers = || {
            stat::Entity::find()
                .select_only()
                .column(stat::Column::UserId)
                .filter(stat::Column::GuildId.eq(guild_id))
                .filter(among(Expr::col(stat::Column::UserId), ids))
        };
        let first_message = of_newcomers()
            .expr_as(Func::min(Expr::col(stat::Column::DateKey)), "first_day")
            .filter(stat::Column::DateKey.gte(key(range.start)))
            .filter(stat::Column::MessagesCount.gt(0))
            .group_by(stat::Column::UserId)
            .into_tuple::<(String, String)>()
            .all(db);
        let was_active = Condition::any()
            .add(stat::Column::MessagesCount.gt(0))
            .add(stat::Column::VoiceMinutes.gt(0));
        let active_days = of_newcomers()
            .column(stat::Column::DateKey)
            .filter(stat::Column::DateKey.gte(key(moved(range.start, WEEK_LATER.0))))
            .filter(stat::Column::DateKey.lte(key(moved(range.end, MONTH_LATER.1))))
            .filter(was_active)
            .into_tuple::<(String, String)>()
            .all(db);
        let (first_message, days) = tokio::try_join!(first_message, active_days)?;
        let mut active_days: HashMap<String, Vec<NaiveDate>> = HashMap::new();
        for (user_id, day) in days {
            if let Some(day) = day_of_key(&day) {
                active_days.entry(user_id).or_default().push(day);
            }
        }
        Ok(Self {
            first_message: first_message
                .into_iter()
                .filter_map(|(user_id, day)| Some((user_id, day_of_key(&day)?)))
                .collect(),
            active_days,
        })
    }

    pub fn steps<'a>(&self, arrivals: impl Iterator<Item = &'a Arrival>) -> Steps {
        let today = today();
        let mut steps = Steps::default();
        let mut delays = Vec::new();
        for (user_id, joined_at, left_at) in arrivals {
            let joined_on = joined_at.date();
            steps.joined += 1;
            let settled =
                |left_at: NaiveDateTime| (left_at - *joined_at) > TimeDelta::days(SETTLED_DAYS);
            steps.stayed += usize::from(left_at.is_none_or(settled));
            if let Some(first) = self.first_message.get(user_id)
                && *first >= joined_on
            {
                steps.first_message += 1;
                delays.push((*first - joined_on).num_days() as f64);
            }
            let since = (today - joined_on).num_days();
            let was_active = |(from, to): (i64, i64)| {
                self.active_days.get(user_id).is_some_and(|days| {
                    days.iter()
                        .any(|day| (from..=to).contains(&(*day - joined_on).num_days()))
                })
            };
            if since > WEEK_LATER.1 {
                steps.eligible7 += 1;
                steps.active7 += usize::from(was_active(WEEK_LATER));
            }
            if since > MONTH_LATER.1 {
                steps.eligible30 += 1;
                steps.active30 += usize::from(was_active(MONTH_LATER));
            }
        }
        steps.median_days_to_first_message = median(delays);
        steps
    }
}
