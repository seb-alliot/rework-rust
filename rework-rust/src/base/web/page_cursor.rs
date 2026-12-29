//! Where a long list goes on: under the last line shown, named by what the
//! list is sorted on and its identifier. That line may be gone since.
use runique::prelude::{ColumnTrait, DateTime, NaiveDateTime};
use runique::sea_orm::{Condition, Value};

const LONGEST_ID: usize = 40;

/// The last line of a page: what it is sorted on, and its identifier.
pub struct After<T>(pub T, pub String);

/// `text` cut in its number and its identifier.
fn cursor_parts(text: &str) -> Option<(&str, &str)> {
    let (number, id) = text.split_once('_')?;
    let is_id =
        (1..=LONGEST_ID).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric());
    is_id.then_some((number, id))
}

fn is_digits(text: &str, longest: usize) -> bool {
    (1..=longest).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// After a line of that date.
pub fn after_date(text: &str) -> Option<After<NaiveDateTime>> {
    let (milliseconds, id) = cursor_parts(text).filter(|(number, _)| is_digits(number, 15))?;
    let date = DateTime::from_timestamp_millis(milliseconds.parse().ok()?)?;
    Some(After(date.naive_utc(), id.to_string()))
}

/// After a line of that score.
pub fn after_score(text: &str) -> Option<After<i32>> {
    let (score, id) = cursor_parts(text)
        .filter(|(number, _)| is_digits(number.strip_prefix('-').unwrap_or(number), 9))?;
    Some(After(score.parse().ok()?, id.to_string()))
}

pub fn of_date(date: &NaiveDateTime, id: &str) -> String {
    format!("{}_{id}", date.and_utc().timestamp_millis())
}

pub fn of_score(score: i32, id: &str) -> String {
    format!("{score}_{id}")
}

impl<T: Into<Value> + Clone> After<T> {
    /// The lines under it, in a list sorted on `sorted` then on `id`, both
    /// from the largest.
    pub fn under<C: ColumnTrait>(&self, sorted: C, id: C) -> Condition {
        let After(value, last_id) = self;
        let same = Condition::all()
            .add(sorted.eq(value.clone()))
            .add(id.lt(last_id.as_str()));
        Condition::any().add(sorted.lt(value.clone())).add(same)
    }
}
