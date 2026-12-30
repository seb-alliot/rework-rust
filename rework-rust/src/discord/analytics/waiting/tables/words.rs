//! How many times each word was written on a server in a day. Neither the messages nor who
//! wrote them.
use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting, added_to, adds_up};
use entities_measures::guild_word_stat as word;

#[derive(Default, PartialEq)]
pub struct WordDay {
    pub times: i32,
}

adds_up!(WordDay: times);

impl Counts for WordDay {
    type Key = (u64, NaiveDate, String);
    type Row = word::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.word_days
    }

    fn row(&self, (guild, date, written): &Self::Key) -> Self::Row {
        word::ActiveModel {
            guild_id: Set(guild.to_string()),
            date_key: Set(date.to_string()),
            word: Set(written.clone()),
            count: Set(self.times),
        }
    }

    fn on_conflict() -> OnConflict {
        use word::Column;

        added_to(
            &[Column::GuildId, Column::DateKey, Column::Word],
            &[Column::Count],
        )
    }
}
