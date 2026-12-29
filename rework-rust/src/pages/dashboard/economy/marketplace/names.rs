//! What every tab writes the same way: the members, the prices and the dates.
use runique::{chrono_tz::Tz, prelude::*};

use super::answer::People;
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::writing::translated_texts::{day, number, text_with};

/// Who reads the page, and where the server is.
pub struct Reader<'a> {
    pub zone: Tz,
    pub files: MemberFiles<'a>,
}

impl Reader<'_> {
    /// Their id for who isn't in `people`.
    pub fn member(&self, id: &str, people: &People) -> ShownMember {
        let known = people.get(id);
        let name = known.and_then(|person| person.display_name.as_deref());
        let avatar_url = known.and_then(|person| person.avatar_url.as_deref());
        self.files.show(id, name, avatar_url)
    }

    pub fn day(&self, date: &DateTime<Utc>) -> String {
        day(date, &self.zone)
    }
}

/// `1 200 coins`
pub fn coins(amount: i64) -> String {
    text_with("mar_price_coins", &[("price", &number(amount))])
}

/// The text `name`, whose `{amount}` is so many coins.
pub fn with_coins(name: &str, amount: i64) -> String {
    text_with(name, &[("amount", &coins(amount))])
}
