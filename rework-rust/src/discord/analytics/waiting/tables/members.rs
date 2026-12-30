//! What a member did in a day, what they received, and who they talked with.
use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting, added_to, adds_up};
use base_database::db::now;
use entities_measures::member_daily_stat as day;
use entities_wrapped_recaps::{
    member_gain_daily_stat as gain, member_hourly_stat as hour, member_role_gain as role,
    voice_co_presence_daily_stat as pair,
};

#[derive(Default, PartialEq)]
pub struct MemberDay {
    pub messages: i32,
    pub voice_minutes: i32,
    pub reactions: i32,
    pub threads: i32,
    pub replies: i32,
}

adds_up!(MemberDay: messages, voice_minutes, reactions, threads, replies);

impl Counts for MemberDay {
    type Key = (u64, u64, NaiveDate);
    type Row = day::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.member_days
    }

    fn row(&self, (guild, member, date): &Self::Key) -> Self::Row {
        day::ActiveModel {
            guild_id: Set(guild.to_string()),
            user_id: Set(member.to_string()),
            date_key: Set(date.to_string()),
            messages_count: Set(self.messages),
            voice_minutes: Set(self.voice_minutes),
            reactions_count: Set(self.reactions),
            threads_created: Set(self.threads),
            replies_count: Set(self.replies),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use day::Column;

        added_to(
            &[Column::GuildId, Column::UserId, Column::DateKey],
            &[
                Column::MessagesCount,
                Column::VoiceMinutes,
                Column::ReactionsCount,
                Column::ThreadsCreated,
                Column::RepliesCount,
            ],
        )
        .update_column(Column::UpdatedAt)
        .to_owned()
    }
}

#[derive(Default, PartialEq)]
pub struct MemberHour {
    pub messages: i32,
}

adds_up!(MemberHour: messages);

impl Counts for MemberHour {
    type Key = (u64, u64, NaiveDate, i32);
    type Row = hour::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.member_hours
    }

    fn row(&self, (guild, member, date, hour): &Self::Key) -> Self::Row {
        hour::ActiveModel {
            guild_id: Set(guild.to_string()),
            user_id: Set(member.to_string()),
            date_key: Set(date.to_string()),
            hour: Set(*hour),
            messages_count: Set(self.messages),
        }
    }

    fn on_conflict() -> OnConflict {
        use hour::Column;

        added_to(
            &[
                Column::GuildId,
                Column::UserId,
                Column::DateKey,
                Column::Hour,
            ],
            &[Column::MessagesCount],
        )
    }
}

/// The TypeScript bot adds what is won in experience, coins and objects to the same lines.
#[derive(Default, PartialEq)]
pub struct GainDay {
    /// Less those taken off.
    pub reactions_received: i32,
}

adds_up!(GainDay: reactions_received);

impl Counts for GainDay {
    type Key = (u64, u64, NaiveDate);
    type Row = gain::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.gain_days
    }

    fn row(&self, (guild, member, date): &Self::Key) -> Self::Row {
        gain::ActiveModel {
            guild_id: Set(guild.to_string()),
            user_id: Set(member.to_string()),
            date_key: Set(date.to_string()),
            reactions_received: Set(self.reactions_received),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use gain::Column;

        added_to(
            &[Column::GuildId, Column::UserId, Column::DateKey],
            &[Column::ReactionsReceived],
        )
    }
}

/// How many times the member received the role.
#[derive(Default, PartialEq)]
pub struct RoleDay {
    pub gains: i32,
}

adds_up!(RoleDay: gains);

impl Counts for RoleDay {
    type Key = (u64, u64, u64, NaiveDate);
    type Row = role::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.role_days
    }

    fn row(&self, (guild, member, role, date): &Self::Key) -> Self::Row {
        role::ActiveModel {
            guild_id: Set(guild.to_string()),
            user_id: Set(member.to_string()),
            role_id: Set(role.to_string()),
            date_key: Set(date.to_string()),
            gains: Set(self.gains),
        }
    }

    fn on_conflict() -> OnConflict {
        use role::Column;

        added_to(
            &[
                Column::GuildId,
                Column::UserId,
                Column::RoleId,
                Column::DateKey,
            ],
            &[Column::Gains],
        )
    }
}

/// The minutes two members spent in the same voice channel.
#[derive(Default, PartialEq)]
pub struct PairDay {
    pub minutes: i32,
}

adds_up!(PairDay: minutes);

impl Counts for PairDay {
    type Key = (u64, u64, u64, NaiveDate);
    type Row = pair::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.pair_days
    }

    fn row(&self, (guild, one, other, date): &Self::Key) -> Self::Row {
        // As texts, in the order the TypeScript bot sorts them: "100" comes before "99".
        let mut members = [one.to_string(), other.to_string()];
        members.sort_unstable();
        let [first, second] = members;
        pair::ActiveModel {
            guild_id: Set(guild.to_string()),
            user_id_a: Set(first),
            user_id_b: Set(second),
            date_key: Set(date.to_string()),
            minutes: Set(self.minutes),
        }
    }

    fn on_conflict() -> OnConflict {
        use pair::Column;

        added_to(
            &[
                Column::GuildId,
                Column::UserIdA,
                Column::UserIdB,
                Column::DateKey,
            ],
            &[Column::Minutes],
        )
    }
}
