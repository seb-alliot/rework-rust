//! What happened in a channel in a day, and to each of its messages.
use std::ops::AddAssign;

use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting, added_to, adds_up};
use base_database::db::now;
use discord_shared::server::counts::adding_up::largest;
use entities_measures::channel_daily_stat as day;
use entities_wrapped_recaps::message_reaction_daily_stat as message;

#[derive(Default, PartialEq)]
pub struct ChannelDay {
    pub messages: i32,
    pub voice_minutes: i32,
    /// How many different members wrote there since the day began: never added up.
    pub authors: i32,
}

impl AddAssign for ChannelDay {
    fn add_assign(&mut self, more: Self) {
        self.messages += more.messages;
        self.voice_minutes += more.voice_minutes;
        self.authors = Ord::max(self.authors, more.authors);
    }
}

impl Counts for ChannelDay {
    type Key = (u64, u64, NaiveDate);
    type Row = day::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.channel_days
    }

    fn row(&self, (guild, channel, date): &Self::Key) -> Self::Row {
        day::ActiveModel {
            guild_id: Set(guild.to_string()),
            channel_id: Set(channel.to_string()),
            date_key: Set(date.to_string()),
            messages_count: Set(self.messages),
            voice_minutes: Set(self.voice_minutes),
            unique_authors: Set(self.authors),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use day::Column;

        added_to(
            &[Column::GuildId, Column::ChannelId, Column::DateKey],
            &[Column::MessagesCount, Column::VoiceMinutes],
        )
        .value(Column::UniqueAuthors, largest(Column::UniqueAuthors))
        .update_column(Column::UpdatedAt)
        .to_owned()
    }
}

/// The reactions a message received, less those taken off.
#[derive(Default, PartialEq)]
pub struct MessageDay {
    pub reactions: i32,
}

adds_up!(MessageDay: reactions);

impl Counts for MessageDay {
    type Key = (u64, u64, u64, NaiveDate);
    type Row = message::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.message_days
    }

    fn row(&self, (guild, channel, message, date): &Self::Key) -> Self::Row {
        message::ActiveModel {
            guild_id: Set(guild.to_string()),
            date_key: Set(date.to_string()),
            channel_id: Set(channel.to_string()),
            message_id: Set(message.to_string()),
            reactions_count: Set(self.reactions),
        }
    }

    fn on_conflict() -> OnConflict {
        use message::Column;

        added_to(
            &[
                Column::GuildId,
                Column::DateKey,
                Column::ChannelId,
                Column::MessageId,
            ],
            &[Column::ReactionsCount],
        )
    }
}
