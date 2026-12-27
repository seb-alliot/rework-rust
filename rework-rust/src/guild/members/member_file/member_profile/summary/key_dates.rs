//! The dates to remember of a member: the next anniversary of the day they joined, their
//! birthday when they gave it, and the end of their sanction. The days are those of the
//! reader's time zone.
use chrono::{Datelike, NaiveDate, TimeZone};
use chrono_tz::Tz;
use runique::{prelude::*, utils::aliases::ADb};

use base_database::db::now;
use base_scheduling::calendar::next_celebration;
use base_writing::format::IsoDate;
use entities_community_life::member_birthday as birthday;
use entities_sanctions::sanction::{self, SanctionStatus, SanctionType};

/// Their day and their month. The staff sees them without the member showing them in the
/// calendar of the server.
pub(super) async fn birthday(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Option<(i32, i32)>, DbErr> {
    birthday::Entity::find()
        .select_only()
        .columns([birthday::Column::Day, birthday::Column::Month])
        .filter(birthday::Column::GuildId.eq(data_id))
        .filter(birthday::Column::UserId.eq(user_id))
        .into_tuple()
        .one(db)
        .await
}

/// The first of their sanctions to end.
pub(super) async fn sanction_end(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Option<(SanctionType, NaiveDateTime)>, DbErr> {
    sanction::Entity::find()
        .select_only()
        .columns([sanction::Column::Kind, sanction::Column::ExpiresAt])
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::TargetUserId.eq(user_id))
        .filter(sanction::Column::Status.eq(SanctionStatus::Active))
        .filter(sanction::Column::ArchivedAt.is_null())
        .filter(sanction::Column::ExpiresAt.gt(now()))
        .order_by_asc(sanction::Column::ExpiresAt)
        .into_tuple()
        .one(db)
        .await
}

/// A date to remember, with what its kind tells more.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct KeyDate {
    kind: &'static str,
    on: NaiveDate,
    in_days: i64,
    /// How many years an anniversary makes.
    #[serde(skip_serializing_if = "Option::is_none")]
    years: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sanction_type: Option<&'static str>,
    /// When a sanction ends, to the second.
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<IsoDate>,
}

/// The closest first.
pub(super) fn key_dates(
    zone: Tz,
    joined: Option<NaiveDateTime>,
    birthday: Option<(i32, i32)>,
    sanction_end: Option<(SanctionType, NaiveDateTime)>,
) -> Vec<KeyDate> {
    let day_of = |at: &NaiveDateTime| zone.from_utc_datetime(at).date_naive();
    let today = day_of(&now());
    let date = |kind: &'static str, on: NaiveDate| KeyDate {
        kind,
        on,
        in_days: (on - today).num_days(),
        years: None,
        sanction_type: None,
        at: None,
    };
    let mut dates = Vec::new();
    if let Some((next, years)) = joined
        .map(|joined| day_of(&joined))
        .and_then(|joined| next_anniversary(joined, today))
    {
        dates.push(KeyDate {
            years: Some(years),
            ..date("join_anniversary", next)
        });
    }
    if let Some(next) = birthday.and_then(|(day, month)| next_celebration(day, month, today)) {
        dates.push(date("birthday", next));
    }
    if let Some((kind, at)) = sanction_end {
        dates.push(KeyDate {
            sanction_type: Some(kind.db_value()),
            at: Some(IsoDate(at)),
            ..date("sanction_end", day_of(&at))
        });
    }
    dates.sort_by_key(|date| date.in_days);
    dates
}

/// The next time the day they joined comes back, and how many years it makes: never the
/// day itself, whose first anniversary is a year later.
fn next_anniversary(joined: NaiveDate, today: NaiveDate) -> Option<(NaiveDate, i32)> {
    if joined > today {
        return None;
    }
    let from = if joined.year() == today.year() {
        NaiveDate::from_ymd_opt(today.year() + 1, 1, 1)?
    } else {
        today
    };
    let next = next_celebration(joined.day() as i32, joined.month() as i32, from)?;
    Some((next, next.year() - joined.year()))
}
