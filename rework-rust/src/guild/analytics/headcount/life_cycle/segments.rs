//! Which stage of their life on the server a member is at.
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Asterisk, Func};

use crate::reading::{
    periods::{key, moved},
    scope::Scope,
};
use entities_measures::member_daily_stat as stat;

/// Who came less than so many days ago is new, whatever they do.
const NEW_DAYS: i64 = 14;
/// Nothing older is looked at.
const FURTHEST_BACK: i64 = 180;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Segment {
    New,
    Regular,
    Casual,
    Reactivated,
    Declining,
    Dormant,
    Silent,
}

/// How many members are at each stage.
#[derive(Default, Serialize)]
pub struct Counts {
    pub new: usize,
    pub regular: usize,
    pub casual: usize,
    pub reactivated: usize,
    pub declining: usize,
    pub dormant: usize,
    pub silent: usize,
}

impl Counts {
    pub(super) fn add(&mut self, segment: Segment) {
        let count = match segment {
            Segment::New => &mut self.new,
            Segment::Regular => &mut self.regular,
            Segment::Casual => &mut self.casual,
            Segment::Reactivated => &mut self.reactivated,
            Segment::Declining => &mut self.declining,
            Segment::Dormant => &mut self.dormant,
            Segment::Silent => &mut self.silent,
        };
        *count += 1;
    }
}

/// How many days a member was active in each window, counted back from a day.
#[derive(Clone)]
pub(super) struct Windows {
    /// The last fourteen days.
    last_14: i64,
    pub last_28: i64,
    /// The twenty-eight days before those.
    pub previous_28: i64,
    /// The twenty-eight days before the last fourteen.
    before_14: i64,
    /// Before all of them.
    older: i64,
    /// The last active day.
    pub last_day: String,
}

/// What each member active in the six months until `day` did.
pub(super) async fn windows_at(
    db: &ADb,
    guild_id: &str,
    day: NaiveDate,
    scope: &Scope,
) -> Result<HashMap<String, Windows>, DbErr> {
    type Row = (String, i64, i64, i64, i64, i64, String);
    let back = |days: i64| key(moved(day, -days));
    let after = |days: i64| stat::Column::DateKey.gt(back(days));
    let until = |days: i64| stat::Column::DateKey.lte(back(days));
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let within = |from: i64, to: i64| count(Condition::all().add(after(from)).add(until(to)));
    let was_active = Condition::any()
        .add(stat::Column::MessagesCount.gt(0))
        .add(stat::Column::VoiceMinutes.gt(0));
    let rows: Vec<Row> = stat::Entity::find()
        .select_only()
        .column(stat::Column::UserId)
        .expr_as(count(Condition::all().add(after(14))), "last_14")
        .expr_as(count(Condition::all().add(after(28))), "last_28")
        .expr_as(within(56, 28), "previous_28")
        .expr_as(within(42, 14), "before_14")
        .expr_as(count(Condition::all().add(until(42))), "older")
        .expr_as(Func::max(Expr::col(stat::Column::DateKey)), "last_day")
        .filter(stat::Column::GuildId.eq(guild_id))
        .filter(after(FURTHEST_BACK))
        .filter(until(0))
        .filter(was_active)
        .filter(scope.of_members(Expr::col(stat::Column::UserId)))
        .group_by(stat::Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(
            |(user_id, last_14, last_28, previous_28, before_14, older, last_day)| {
                let windows = Windows {
                    last_14,
                    last_28,
                    previous_28,
                    before_14,
                    older,
                    last_day,
                };
                (user_id, windows)
            },
        )
        .collect())
}

impl Segment {
    /// The first that fits: a newcomer who talks a lot is still new, someone
    /// back from a long silence is reactivated rather than regular.
    pub(super) fn of(windows: Option<&Windows>, joined_days_ago: Option<i64>) -> Self {
        if joined_days_ago.is_some_and(|days| days < NEW_DAYS) {
            return Self::New;
        }
        let Some(windows) = windows else {
            return Self::Silent;
        };
        if windows.last_14 > 0 && windows.before_14 == 0 && windows.older > 0 {
            Self::Reactivated
        } else if windows.previous_28 >= 6 && windows.last_28 * 2 <= windows.previous_28 {
            Self::Declining
        } else if windows.last_28 >= 8 {
            Self::Regular
        } else if windows.last_28 >= 1 {
            Self::Casual
        } else if windows.previous_28 + windows.older > 0 {
            Self::Dormant
        } else {
            Self::Silent
        }
    }
}
