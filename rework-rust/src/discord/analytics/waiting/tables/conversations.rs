//! How long the members wait for an answer in each channel, and who answers and mentions
//! whom, in a day.
use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting, added_to, adds_up};
use base_database::db::now;
use entities_measures::{
    channel_response_daily_stat as response, member_interaction_daily_stat as exchange,
};

/// The turns opened that day. The waits are kept by length, to tell the usual one.
#[derive(Default, PartialEq)]
pub struct ResponseDay {
    pub answered: i32,
    pub unanswered: i32,
    pub seconds: i32,
    pub under_1m: i32,
    pub under_5m: i32,
    pub under_15m: i32,
    pub under_1h: i32,
    pub under_6h: i32,
}

adds_up!(ResponseDay:
    answered, unanswered, seconds, under_1m, under_5m, under_15m, under_1h, under_6h);

impl ResponseDay {
    /// `None` for a turn nobody answered.
    pub fn add(&mut self, seconds: Option<i32>) {
        let Some(seconds) = seconds else {
            self.unanswered += 1;
            return;
        };
        self.answered += 1;
        self.seconds += seconds;
        let same = match seconds {
            ..60 => &mut self.under_1m,
            60..300 => &mut self.under_5m,
            300..900 => &mut self.under_15m,
            900..3600 => &mut self.under_1h,
            _ => &mut self.under_6h,
        };
        *same += 1;
    }
}

impl Counts for ResponseDay {
    type Key = (u64, NaiveDate, u64);
    type Row = response::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.response_days
    }

    fn row(&self, (guild, date, channel): &Self::Key) -> Self::Row {
        response::ActiveModel {
            guild_id: Set(guild.to_string()),
            date_key: Set(date.to_string()),
            channel_id: Set(channel.to_string()),
            answered: Set(self.answered),
            unanswered: Set(self.unanswered),
            delay_sum_sec: Set(self.seconds),
            under1m: Set(self.under_1m),
            under5m: Set(self.under_5m),
            under15m: Set(self.under_15m),
            under1h: Set(self.under_1h),
            under6h: Set(self.under_6h),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use response::Column;

        added_to(
            &[Column::GuildId, Column::DateKey, Column::ChannelId],
            &[
                Column::Answered,
                Column::Unanswered,
                Column::DelaySumSec,
                Column::Under1m,
                Column::Under5m,
                Column::Under15m,
                Column::Under1h,
                Column::Under6h,
            ],
        )
        .update_column(Column::UpdatedAt)
        .to_owned()
    }
}

/// What a member said to another.
#[derive(Default, PartialEq)]
pub struct ExchangeDay {
    pub replies: i32,
    pub mentions: i32,
}

adds_up!(ExchangeDay: replies, mentions);

impl Counts for ExchangeDay {
    /// By server, day, who speaks then to whom.
    type Key = (u64, NaiveDate, u64, u64);
    type Row = exchange::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.exchange_days
    }

    fn row(&self, (guild, date, member, target): &Self::Key) -> Self::Row {
        exchange::ActiveModel {
            guild_id: Set(guild.to_string()),
            date_key: Set(date.to_string()),
            user_id: Set(member.to_string()),
            target_user_id: Set(target.to_string()),
            replies: Set(self.replies),
            mentions: Set(self.mentions),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use exchange::Column;

        added_to(
            &[
                Column::GuildId,
                Column::DateKey,
                Column::UserId,
                Column::TargetUserId,
            ],
            &[Column::Replies, Column::Mentions],
        )
        .update_column(Column::UpdatedAt)
        .to_owned()
    }
}
