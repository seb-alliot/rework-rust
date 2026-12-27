//! The dates to remember of a member: the next anniversary of the day they joined, their
//! birthday when they gave it, and the end of their sanction. The days are those of the
//! reader's time zone.
use chrono::{Datelike, NaiveDate, TimeZone};
use chrono_tz::Tz;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use base_database::db::now;
use base_scheduling::calendar::next_celebration;
use base_writing::format::iso_date;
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

/// The closest first.
pub(super) fn key_dates(
    zone: Tz,
    joined: Option<NaiveDateTime>,
    birthday: Option<(i32, i32)>,
    sanction_end: Option<(SanctionType, NaiveDateTime)>,
) -> Vec<Value> {
    let day_of = |at: &NaiveDateTime| zone.from_utc_datetime(at).date_naive();
    let today = day_of(&now());
    let days_to = |day: NaiveDate| (day - today).num_days();
    let mut dates = Vec::new();
    if let Some((next, years)) = joined
        .map(|joined| day_of(&joined))
        .and_then(|joined| next_anniversary(joined, today))
    {
        dates.push((
            days_to(next),
            json!({ "kind": "join_anniversary", "on": next, "years": years }),
        ));
    }
    if let Some(next) = birthday.and_then(|(day, month)| next_celebration(day, month, today)) {
        dates.push((days_to(next), json!({ "kind": "birthday", "on": next })));
    }
    if let Some((kind, at)) = sanction_end {
        let day = day_of(&at);
        dates.push((
            days_to(day),
            json!({
                "kind": "sanction_end",
                "on": day,
                "sanctionType": kind.db_value(),
                "at": iso_date(&at),
            }),
        ));
    }
    dates.sort_by_key(|(in_days, _)| *in_days);
    let dates = dates.into_iter().map(|(in_days, mut date)| {
        date["inDays"] = json!(in_days);
        date
    });
    dates.collect()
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
