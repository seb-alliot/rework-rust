//! The dates an event can be given: one that is gone would announce what nobody can
//! come to any more.
use runique::chrono::{NaiveTime, TimeDelta};
use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::{self, ActiveValue};

use super::bad_request;
use base_database::db::now;
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use entities_community_life::event::{ActiveModel, EventStatus, EventType, Model};

#[derive(Default)]
struct Dates {
    starts_at: Option<NaiveDateTime>,
    ends_at: Option<NaiveDateTime>,
}

/// What the event holds once `sent` is saved.
fn kept<'a, T>(sent: &'a ActiveValue<Option<T>>, current: Option<&'a Option<T>>) -> Option<&'a T>
where
    Option<T>: Into<sea_orm::Value>,
{
    match sent {
        ActiveValue::Set(value) | ActiveValue::Unchanged(value) => value.as_ref(),
        ActiveValue::NotSet => current?.as_ref(),
    }
}

/// The end of the last day of an advent calendar, wherever its members are.
fn calendar_end(config: &Value) -> Option<NaiveDateTime> {
    let first: NaiveDate = config["startDate"].as_str()?.parse().ok()?;
    let days = TimeDelta::try_days(config["days"].as_i64()? + 1)?;
    first.and_time(NaiveTime::MIN).checked_add_signed(days)
}

impl Dates {
    fn of(kind: &EventType, trigger: Option<(&str, &str)>, config: Option<&Value>) -> Self {
        let date = |name: &str| date_in(config?.get(name)?.as_str()?);
        match kind {
            // One under way is still prepared: only its end counts.
            EventType::Advent => Self {
                ends_at: config.and_then(calendar_end),
                ..Self::default()
            },
            EventType::EggHunt => Self {
                ends_at: date("endAt"),
                ..Self::default()
            },
            _ => Self {
                starts_at: trigger
                    .filter(|(name, _)| *name == "SCHEDULED")
                    .and_then(|(_, value)| date_in(value)),
                ends_at: date("endTime"),
            },
        }
    }
}

/// Whether a date is another one than before, to the minute: the pages show no more.
fn is_moved(sent: Option<NaiveDateTime>, before: Option<NaiveDateTime>) -> bool {
    let minute = |at: NaiveDateTime| at.and_utc().timestamp().div_euclid(60);
    sent.map(minute) != before.map(minute)
}

/// Refuses in `row` a date that is gone, and an end before the start. An event already
/// published keeps the dates it has: it may have started.
pub(super) fn check(
    kind: &EventType,
    row: &ActiveModel,
    current: Option<&Model>,
) -> Result<(), Failure> {
    let trigger = kept(&row.trigger_type, current.map(|event| &event.trigger_type)).zip(kept(
        &row.trigger_value,
        current.map(|event| &event.trigger_value),
    ));
    let trigger = trigger.map(|(name, value)| (name.as_str(), value.as_str()));
    let config = kept(&row.config, current.map(|event| &event.config));
    let sent = Dates::of(kind, trigger, config);

    let published = current.filter(|event| event.status != EventStatus::Draft);
    let before = published.map_or_else(Dates::default, |event| {
        let trigger = event
            .trigger_type
            .as_deref()
            .zip(event.trigger_value.as_deref());
        Dates::of(kind, trigger, event.config.as_ref())
    });
    let new_start = is_moved(sent.starts_at, before.starts_at);
    let new_end = is_moved(sent.ends_at, before.ends_at);

    let is_gone = |date: Option<NaiveDateTime>| date.is_some_and(|date| date <= now());
    if new_start && is_gone(sent.starts_at) {
        return Err(bad_request("api.event_start_past"));
    }
    let is_reversed = sent
        .starts_at
        .zip(sent.ends_at)
        .is_some_and(|(start, end)| end <= start);
    if (new_start || new_end) && is_reversed {
        return Err(bad_request("api.event_end_before_start"));
    }
    if new_end && is_gone(sent.ends_at) {
        return Err(bad_request("api.event_end_past"));
    }
    Ok(())
}
