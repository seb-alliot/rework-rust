//! What a server did in a day, and in each of its hours.
use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting, added_to, adds_up};
use base_database::db::now;
use entities_measures::{guild_daily_stat as day, guild_hourly_stat as hour};

#[derive(Default, PartialEq)]
pub struct ServerDay {
    pub messages: i32,
    pub voice_minutes: i32,
    pub voice_sessions: i32,
    pub joined: i32,
    pub left: i32,
    pub reactions: i32,
}

adds_up!(ServerDay: messages, voice_minutes, voice_sessions, joined, left, reactions);

impl Counts for ServerDay {
    type Key = (u64, NaiveDate);
    type Row = day::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.server_days
    }

    fn row(&self, (guild, date): &Self::Key) -> Self::Row {
        day::ActiveModel {
            guild_id: Set(guild.to_string()),
            date_key: Set(date.to_string()),
            messages_count: Set(self.messages),
            voice_minutes: Set(self.voice_minutes),
            voice_sessions_count: Set(self.voice_sessions),
            members_joined: Set(self.joined),
            members_left: Set(self.left),
            reactions_count: Set(self.reactions),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use day::Column;

        added_to(
            &[Column::GuildId, Column::DateKey],
            &[
                Column::MessagesCount,
                Column::VoiceMinutes,
                Column::VoiceSessionsCount,
                Column::MembersJoined,
                Column::MembersLeft,
                Column::ReactionsCount,
            ],
        )
        .update_column(Column::UpdatedAt)
        .to_owned()
    }
}

#[derive(Default, PartialEq)]
pub struct ServerHour {
    pub messages: i32,
    pub voice_minutes: i32,
    pub joined: i32,
    pub left: i32,
    pub reactions: i32,
    pub threads: i32,
}

adds_up!(ServerHour: messages, voice_minutes, joined, left, reactions, threads);

impl Counts for ServerHour {
    type Key = (u64, NaiveDate, i32);
    type Row = hour::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.server_hours
    }

    fn row(&self, (guild, date, hour): &Self::Key) -> Self::Row {
        hour::ActiveModel {
            guild_id: Set(guild.to_string()),
            date_key: Set(date.to_string()),
            hour: Set(*hour),
            messages_count: Set(self.messages),
            voice_minutes: Set(self.voice_minutes),
            joins_count: Set(self.joined),
            leaves_count: Set(self.left),
            reactions_count: Set(self.reactions),
            threads_count: Set(self.threads),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use hour::Column;

        added_to(
            &[Column::GuildId, Column::DateKey, Column::Hour],
            &[
                Column::MessagesCount,
                Column::VoiceMinutes,
                Column::JoinsCount,
                Column::LeavesCount,
                Column::ReactionsCount,
                Column::ThreadsCount,
            ],
        )
        .update_column(Column::UpdatedAt)
        .to_owned()
    }
}
