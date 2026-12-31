//! What a bridge between channels relayed in a day, channel by channel.
use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting, added_to, adds_up};
use base_database::db::now;
use entities_channels::channel_link_group_daily_stat as day;

#[derive(Default, PartialEq)]
pub struct BridgeDay {
    /// The messages written in the channel that reached another.
    pub sent: i32,
    /// The copies that came to it.
    pub received: i32,
    /// Those lost on the way to it.
    pub failed: i32,
}

adds_up!(BridgeDay: sent, received, failed);

impl Counts for BridgeDay {
    /// By bridge, day, server then channel.
    type Key = (String, NaiveDate, String, String);
    type Row = day::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.bridge_days
    }

    fn row(&self, (bridge, date, guild, channel): &Self::Key) -> Self::Row {
        day::ActiveModel {
            group_id: Set(bridge.clone()),
            date_key: Set(date.to_string()),
            guild_id: Set(guild.clone()),
            channel_id: Set(channel.clone()),
            sent: Set(self.sent),
            received: Set(self.received),
            failed: Set(self.failed),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use day::Column;

        added_to(
            &[
                Column::GroupId,
                Column::DateKey,
                Column::GuildId,
                Column::ChannelId,
            ],
            &[Column::Sent, Column::Received, Column::Failed],
        )
        .update_column(Column::UpdatedAt)
        .to_owned()
    }
}
